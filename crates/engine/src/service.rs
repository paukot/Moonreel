// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine of the running app: the active pack and its mode, the caches, the stored
//! addresses of shows and the health log around the two ways to run ani-cli
//! (docs/04-engine-ani-cli.md).

use std::collections::HashMap;
use std::env::join_paths;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, SourceRef, SourceRefKind, SourceShow};
use moonreel_common::time::unix_now;
use moonreel_storage::{Database, StorageError, StoredSource};
use moonreel_tools::discovery::{Discovery, Found, Origin, Tool, ToolState};
use tokio::sync::watch;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::bridge::{Bridge, BridgeFailure};
use crate::bundled::PackFolders;
use crate::cache::{Cache, EPISODES_KEPT, SearchKey, ShowKey};
use crate::env::{EngineEnv, ca_bundle};
use crate::error::EngineError;
use crate::exact_match::{exact_matches, normalise};
use crate::fallback::{self, Fallback, bare_query};
use crate::fallback_parser::is_episode;
use crate::health::{Entry, Health};
use crate::launcher::{Launcher, Shell};
use crate::limits::Limits;
use crate::link_choice;
use crate::pack::{Bundled, ModeScope, Pack, PackList, Trust, blocking};
use crate::runner::Runner;
use crate::select::{self, Active, Sources};
use crate::source_ref::{self, Lookups, Other};
use crate::started_by::StartedBy;
use crate::types::{
    Engine, EngineHealth, EngineMode, EngineStatus, HealthStep, LastUse, LimitedBy, Operation,
    Resolved, SearchOpts, Shows, StepOutcome, WantedShow,
};

mod trial;

/// How long an unmatched show keeps its local ID after the last search that gave it.
const UNMATCHED_KEPT_S: i64 = 30 * 24 * 60 * 60;

/// What the host gives the engine.
pub struct EngineParts {
    pub runner: Arc<dyn Runner>,
    pub database: Database,
    pub discovery: Arc<Discovery>,
    pub env: EngineEnv,
    pub folders: PackFolders,
    /// The pack of this build, from [`Bundled::read`].
    pub bundled: Bundled,
    /// What else it may run, see [`EngineService::set_list`].
    pub listed: PackList,
    pub shows: Arc<dyn Shows>,
    /// Runs every pack in fallback mode, to try that mode with a bridge that fits.
    pub force_fallback: bool,
}

pub struct EngineService {
    parts: EngineParts,
    limits: Arc<Limits>,
    cache: Cache,
    lookups: Lookups,
    /// What resolves of this run have said of addresses that were kept for another show.
    /// `source_refs` has room for one address of each show, and one show can be found at many.
    named: Mutex<HashMap<SourceRef, AnilistId>>,
    health: Health,
    /// The setting `network.proxy`, which can change while the app runs.
    proxy: RwLock<String>,
    listed: RwLock<PackList>,
    active: RwLock<Result<Arc<Active>, EngineError>>,
    status: watch::Sender<EngineStatus>,
    /// Whether the last run that says got to the source.
    reach: watch::Sender<bool>,
    source_used: watch::Sender<()>,
}

/// Where a show is asked for.
struct Place {
    active: Arc<Active>,
    address: SourceRef,
    id: Option<AnilistId>,
    /// The user chose this address for the show.
    manual: bool,
    /// The ID comes from comparing titles, so a resolve may name another.
    guessed: bool,
}

impl Place {
    fn key(&self) -> ShowKey {
        match self.id {
            Some(id) => ShowKey::Anilist(id, self.address.provider.clone()),
            None => ShowKey::Unmatched(self.address.clone()),
        }
    }

    /// None where sub and dub have the same list.
    fn list_mode(&self, mode: Mode) -> Option<Mode> {
        self.active.request_mode(mode)
    }
}

impl Active {
    fn request_mode(&self, mode: Mode) -> Option<Mode> {
        (self.mode_scope == ModeScope::All).then_some(mode)
    }

    fn provider(&self) -> &str {
        &self.pack.info.provider
    }

    fn limited_by(&self) -> Option<LimitedBy> {
        match self.mode {
            EngineMode::Bridge => None,
            EngineMode::Fallback if self.pack.bridge().is_none() => Some(LimitedBy::NoBridge),
            EngineMode::Fallback if self.forced => Some(LimitedBy::Forced),
            EngineMode::Fallback => Some(LimitedBy::Mismatch),
        }
    }
}

/// What the engine keeps in the database makes it better, not possible. A failure there is
/// logged and must not cost the user an answer.
pub(crate) fn or_default<T: Default>(result: Result<T, StorageError>) -> T {
    result.unwrap_or_else(|error| {
        tracing::warn!(%error, "the engine could not use the database");
        T::default()
    })
}

impl EngineService {
    /// Never fails: without a usable pack each operation says why. Contacts nothing.
    pub async fn start(parts: EngineParts) -> Self {
        if let Err(error) = empty(&parts.env.scratch).await {
            tracing::warn!(%error, "the scratch folder could not be emptied");
        }
        let old = unix_now() - UNMATCHED_KEPT_S;
        or_default(parts.database.delete_unmatched_before(old).await);
        let service = Self {
            limits: Arc::default(),
            cache: Cache::default(),
            lookups: Lookups::default(),
            named: Mutex::default(),
            health: Health::new(parts.database.clone()),
            proxy: RwLock::new(parts.env.proxy.clone()),
            listed: RwLock::new(parts.listed.clone()),
            active: RwLock::new(Err(EngineError::NoPack)),
            status: watch::Sender::new(EngineStatus::default()),
            reach: watch::Sender::new(true),
            source_used: watch::Sender::new(()),
            parts,
        };
        let listed = service.listed();
        match select::choose_pack(service.sources(&listed)).await {
            Ok((pack, trust)) => service.activate(pack, trust).await,
            Err(error) => service.run_none(error).await,
        }
        service
    }

    /// What it may run from now on, besides the pack of this build. The active pack goes on
    /// until [`EngineService::use_pack`].
    pub fn set_list(&self, listed: PackList) {
        *self.listed.write().unwrap_or_else(PoisonError::into_inner) = listed;
    }

    /// Runs another installed pack from now on, or none, for want of one that may run. A pack
    /// that cannot be used is not taken, and the one before goes on. `passed`: its test has
    /// just shown that the source works with it.
    pub async fn use_pack(&self, id: Option<&str>, passed: bool) {
        let Some(id) = id else {
            let pack = self.parts.bundled.id.clone();
            return self.run_none(EngineError::PackRevoked { pack }).await;
        };
        match select::open(self.sources(&self.listed()), id).await {
            Ok((pack, trust)) => {
                self.activate(pack, trust).await;
                if passed {
                    self.health.clear();
                }
            }
            Err(error) => tracing::warn!(%error, "the pack cannot be used"),
        }
    }

    async fn activate(&self, pack: Pack, trust: Trust) {
        let database = &self.parts.database;
        let launcher = self.launcher(&trust, true).await.ok();
        let active =
            select::prepare(database, pack, trust, launcher, self.parts.force_fallback).await;
        let active = select::activate(database, active).await;
        self.replace_active(Ok(Arc::new(active))).await;
    }

    async fn run_none(&self, error: EngineError) {
        tracing::error!(%error, "there is no usable engine pack");
        self.replace_active(Err(error)).await;
    }

    async fn replace_active(&self, active: Result<Arc<Active>, EngineError>) {
        self.cache.clear();
        *self.active.write().unwrap_or_else(PoisonError::into_inner) = active;
        self.publish_status().await;
    }

    fn listed(&self) -> PackList {
        self.listed
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn sources<'a>(&'a self, listed: &'a PackList) -> Sources<'a> {
        Sources {
            database: &self.parts.database,
            folders: &self.parts.folders,
            bundled: &self.parts.bundled,
            listed,
        }
    }

    /// Takes the setting `network.proxy` from the next run on.
    pub fn set_proxy(&self, proxy: String) {
        *self.proxy.write().unwrap_or_else(PoisonError::into_inner) = proxy;
    }

    /// The status now, and every change of it.
    pub fn status_changes(&self) -> watch::Receiver<EngineStatus> {
        self.status.subscribe()
    }

    /// Every report of whether a request got to the source, also one that says what the last
    /// one said. What is answered from the cache reports nothing.
    pub fn reach(&self) -> watch::Receiver<bool> {
        self.reach.subscribe()
    }

    /// Changes whenever the source has answered something the user did, whatever it said: also
    /// when the pack in use could not make sense of it.
    pub fn source_used(&self) -> watch::Receiver<()> {
        self.source_used.subscribe()
    }

    /// Whether the banner "the source may have changed" is due, and every change of that.
    pub fn banner(&self) -> watch::Receiver<bool> {
        self.health.banner()
    }

    /// The ID of the pack in use.
    pub fn active_pack(&self) -> Option<String> {
        let active = self.active().ok()?;
        Some(active.pack.info.id.clone())
    }

    fn active(&self) -> Result<Arc<Active>, EngineError> {
        self.active
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    async fn publish_status(&self) {
        let discovery = &self.parts.discovery;
        // The script prefers these too.
        let curl = match self.curl_impersonate().await {
            Some(found) => Some(found.path),
            None => discovery.find(Tool::Curl).await.path().cloned(),
        };
        let active = self.active();
        let problem = active.as_ref().err().cloned().map(Into::into);
        let active = active.ok();
        let info = active.as_ref().map(|active| &active.pack.info);
        let last_use = match info {
            Some(info) => or_default(self.parts.database.last_health(&info.id).await),
            None => None,
        };
        let status = EngineStatus {
            pack: info.map(|info| info.id.clone()),
            ani_cli_version: info.map(|info| info.ani_cli_version.clone()),
            origin: info.map(|info| info.origin),
            mode: active.as_ref().map(|active| active.mode),
            limited_by: active.as_ref().and_then(|active| active.limited_by()),
            problem,
            last_use: last_use.map(|row| LastUse {
                at: row.at,
                code: (row.outcome != "ok").then_some(row.outcome),
            }),
            mode_scope: active
                .as_ref()
                .map_or(ModeScope::default(), |active| active.mode_scope),
            shell: discovery.find(Tool::Sh).await.path().cloned(),
            curl,
            user_agent: active.and_then(|active| active.user_agent.clone()),
        };
        self.status.send_if_modified(|current| {
            let changed = *current != status;
            *current = status;
            changed
        });
    }

    /// To be called when a tool has come, gone or been chosen.
    pub async fn tools_changed(&self) {
        self.publish_status().await;
    }

    /// The one the script will use, if there is any.
    async fn curl_impersonate(&self) -> Option<Found> {
        let state = self.parts.discovery.find(Tool::CurlImpersonate).await;
        let ToolState::Found(found) = state else {
            return None;
        };
        // The script finds it by its name on `PATH`, and not every folder can be in one.
        if found.origin != Origin::System && join_paths(found.path.parent()).is_err() {
            tracing::warn!("curl-impersonate lies in a folder that cannot be part of PATH");
            return None;
        }
        Some(found)
    }

    async fn launcher(&self, trust: &Trust, typed: bool) -> Result<Launcher, EngineError> {
        let shell = self.parts.discovery.find(Tool::Sh).await;
        let Some(program) = shell.path() else {
            return Err(EngineError::RuntimeMissing {
                detail: "no sh was found".into(),
            });
        };
        let brought = self.curl_impersonate().await;
        let brought = brought.filter(|found| found.origin != Origin::System);
        let ca_bundle = match brought {
            Some(_) => ca_bundle(Path::new("/")).await,
            None => None,
        };
        let curl_impersonate = brought.and_then(|found| Some(found.path.parent()?.to_owned()));
        Ok(Launcher {
            runner: self.parts.runner.clone(),
            limits: self.limits.clone(),
            shell: Shell {
                program: program.clone(),
                args: Vec::new(),
            },
            env: EngineEnv {
                proxy: self
                    .proxy
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone(),
                curl_impersonate,
                ca_bundle,
                ..self.parts.env.clone()
            },
            trust: trust.clone(),
            typed,
        })
    }

    async fn bridge(&self, active: &Active, typed: bool) -> Result<Bridge, EngineError> {
        Ok(Bridge {
            launcher: self.launcher(&active.trust, typed).await?,
            pack: active.pack.clone(),
        })
    }

    async fn fallback(&self, active: &Active, typed: bool) -> Result<Fallback, EngineError> {
        Ok(Fallback {
            launcher: self.launcher(&active.trust, typed).await?,
            pack: active.pack.clone(),
        })
    }

    /// The bridge does not fit the script. Remembered for this pack, also after a restart.
    async fn switch_to_fallback(&self, from: &Arc<Active>) -> Arc<Active> {
        let next = Arc::new(Active {
            mode: EngineMode::Fallback,
            ..(**from).clone()
        });
        {
            let mut active = self.active.write().unwrap_or_else(PoisonError::into_inner);
            match &*active {
                Ok(current) if !Arc::ptr_eq(current, from) => return current.clone(),
                _ => *active = Ok(next.clone()),
            }
        }
        let pack = &next.pack.info.id;
        tracing::warn!(%pack, "the bridge does not fit the script, switching to fallback mode");
        or_default(self.parts.database.mark_fallback_only(pack).await);
        self.publish_status().await;
        next
    }

    /// Writes the health row of an operation that has ended. `repeats`: see [`Entry`].
    async fn finish<T>(
        &self,
        operation: Operation,
        show: &str,
        active: &Active,
        started: Instant,
        result: Result<T, BridgeFailure>,
        repeats: bool,
    ) -> Result<T, EngineError> {
        let result = result.map_err(EngineError::from);
        // Other failures do not say whether the source was reached.
        match &result {
            Ok(_) => self.reach.send_replace(true),
            Err(EngineError::Network { .. }) => self.reach.send_replace(false),
            Err(_) => true,
        };
        // A repeated failure can be one without a request.
        let is_by_the_user = StartedBy::of_this_work() == StartedBy::User;
        if is_by_the_user && !repeats && result.as_ref().err().is_none_or(is_an_answer) {
            self.source_used.send_replace(());
        }
        self.health
            .record(Entry {
                operation,
                pack: &active.pack.info.id,
                mode: active.mode,
                show,
                error: result.as_ref().err(),
                took: started.elapsed(),
                repeats,
            })
            .await;
        if result.as_ref().err() != Some(&EngineError::Cancelled) {
            let last_use = LastUse {
                at: unix_now(),
                code: result.as_ref().err().map(|error| error.code().into()),
            };
            self.status.send_if_modified(|status| {
                // Another pack may have taken over meanwhile.
                let is_of_it = status.pack.as_ref() == Some(&active.pack.info.id);
                if is_of_it {
                    status.last_use = Some(last_use);
                }
                is_of_it
            });
        }
        result
    }

    // Search

    /// `wanted` is the show the engine looks for by itself. Such a search has to be a new one,
    /// and its failure is one of that show.
    async fn find_shows(
        &self,
        query: &str,
        mode: Mode,
        wanted: Option<&str>,
    ) -> Result<Vec<SourceShow>, EngineError> {
        let typed = wanted.is_none();
        let query = query.trim();
        let mut active = self.active()?;
        let nothing_to_ask = match active.mode {
            EngineMode::Bridge => query.is_empty(),
            EngineMode::Fallback => bare_query(query).is_empty(),
        };
        if nothing_to_ask {
            return Ok(Vec::new());
        }
        if typed && let Some(shows) = self.cache.search(&search_key(&active, query, mode)) {
            return Ok(self.remember(shows).await);
        }

        let started = Instant::now();
        let mut result = self.search_in(&active, query, mode, typed).await;
        if result == Err(BridgeFailure::Mismatch) {
            active = self.switch_to_fallback(&active).await;
            result = self.search_in(&active, query, mode, typed).await;
        }
        let shows = self
            .finish(
                Operation::Search,
                wanted.unwrap_or(query),
                &active,
                started,
                result,
                false,
            )
            .await?;
        self.cache
            .put_search(search_key(&active, query, mode), shows.clone());
        Ok(self.remember(shows).await)
    }

    async fn search_in(
        &self,
        active: &Arc<Active>,
        query: &str,
        mode: Mode,
        typed: bool,
    ) -> Result<Vec<SourceShow>, BridgeFailure> {
        let cancel = CancellationToken::new();
        match active.mode {
            EngineMode::Bridge => {
                let bridge = self.bridge(active, typed).await?;
                bridge.search(query, mode, &cancel).await
            }
            EngineMode::Fallback => {
                let fallback = self.fallback(active, typed).await?;
                let found = fallback.search(query, mode, &cancel).await?;
                if let (Some(episodes), [show]) = (found.episodes, &found.shows[..]) {
                    let place = Place {
                        active: active.clone(),
                        address: show.source_ref.clone(),
                        id: show.anilist_id,
                        manual: false,
                        guessed: false,
                    };
                    // A list is kept only for a show that is known to be at its address.
                    let database = &self.parts.database;
                    or_default(database.remember_shows(&found.shows, unix_now()).await);
                    self.store_list(&place, mode, &episodes).await;
                }
                Ok(found.shows)
            }
        }
    }

    /// Stores the results and fills in what Moonreel knows about them.
    async fn remember(&self, mut shows: Vec<SourceShow>) -> Vec<SourceShow> {
        let database = &self.parts.database;
        let now = unix_now();
        or_default(database.remember_shows(&shows, now).await);

        for show in shows.iter_mut().filter(|show| show.anilist_id.is_none()) {
            let stored = or_default(database.source_by_address(&show.source_ref).await);
            show.anilist_id = stored
                .filter(StoredSource::is_settled)
                .map(|stored| stored.anilist_id)
                .or_else(|| self.named().get(&show.source_ref).copied());
        }
        let unmatched = |show: &&mut SourceShow| {
            let is_fallback = matches!(show.source_ref.kind, SourceRefKind::Fallback { .. });
            show.anilist_id.is_none() && is_fallback
        };
        let addresses: Vec<_> = shows
            .iter_mut()
            .filter(unmatched)
            .map(|show| show.source_ref.clone())
            .collect();
        if !addresses.is_empty() {
            let ids = or_default(database.remember_unmatched(&addresses, now).await);
            for (show, id) in shows.iter_mut().filter(unmatched).zip(ids) {
                show.local_id = Some(id);
            }
        }
        shows
    }

    // Finding a show

    /// Where `show` is asked for in the active mode. The address of the wanted show counts, also
    /// when it has got another one since. Without it the address tells the show.
    async fn locate(
        &self,
        wanted: Option<AnilistId>,
        show: &SourceRef,
        mode: Mode,
    ) -> Result<Place, EngineError> {
        let database = &self.parts.database;
        let active = self.active()?;
        let mut stored = None;
        if let Some(id) = wanted {
            stored = or_default(database.source_of(id, &show.provider).await);
        }
        if stored.is_none() {
            stored = or_default(database.source_by_address(show).await);
        }
        let id = stored.as_ref().map(|row| row.anilist_id).or(wanted);
        let is_current = stored.as_ref().is_none_or(|row| row.leads_to(show));
        if is_current && source_ref::fits(show, active.provider(), active.mode) {
            return Ok(Place {
                active,
                address: show.clone(),
                id,
                manual: stored.as_ref().is_some_and(|row| row.manual),
                guessed: stored.is_some_and(|row| row.is_guess()),
            });
        }
        let here = match &stored {
            Some(row) if row.provider != active.provider() => {
                or_default(database.source_of(row.anilist_id, active.provider()).await)
            }
            _ => stored.clone(),
        };
        if let Some(row) = &here
            && let Some(address) = address(row, active.mode)
        {
            return Ok(Place {
                active,
                address,
                id,
                manual: row.manual,
                guessed: row.is_guess(),
            });
        }
        self.search_again(id, here.or(stored), Some(show), None, mode)
            .await
    }

    /// Searches a show by the title its source gave it, then by those AniList knows, and keeps
    /// the address that gives. `address` is the one that does not work, and `other` the show it
    /// led to.
    async fn search_again(
        &self,
        id: Option<AnilistId>,
        stored: Option<StoredSource>,
        address: Option<&SourceRef>,
        other: Option<Other>,
        mode: Mode,
    ) -> Result<Place, EngineError> {
        let database = &self.parts.database;
        let manual = stored.as_ref().is_some_and(|row| row.manual);
        let guessed = stored.as_ref().is_some_and(StoredSource::is_guess);
        let is_others = other.as_ref().is_some_and(|other| other.query.is_some());
        let sources_title = stored
            .and_then(|row| row.source_title)
            .or_else(|| match &address?.kind {
                // The title of the other show does not find this one.
                SourceRefKind::Fallback { title, .. } if !is_others => Some(title.clone()),
                _ => None,
            })
            .filter(|title| !title.is_empty());
        let name = match (id, &sources_title) {
            (Some(id), _) => id.0.to_string(),
            (None, Some(title)) => title.clone(),
            (None, None) => return Err(EngineError::ResultShifted),
        };

        let _one_at_a_time = self.lookups.turn(&name).await;
        if let Some(id) = id
            && let Some(place) = self.found_since(id, address).await?
        {
            return Ok(place);
        }
        let mut found = None;
        if let Some(known) = &sources_title {
            let shows = self.look_up(known, mode, &name, other.as_ref()).await?;
            found = source_ref::pick(&shows, id, known);
            // A single result comes without its title. The resolve then checks this one.
            if let Some(found) = &mut found
                && let SourceRefKind::Fallback { title, .. } = &mut found.source_ref.kind
                && title.is_empty()
            {
                title.clone_from(known);
            }
        }
        // An address the user chose is not replaced by another show's, whatever AniList calls it.
        let by_anilist = !manual || sources_title.is_none();
        if let (None, Some(id), true) = (&found, id, by_anilist) {
            let asked = other.as_ref().and_then(|other| other.query.as_deref());
            let mut searched: Vec<_> = sources_title.as_deref().into_iter().chain(asked).collect();
            let titles = self.titles_of(id).await;
            // Nothing tells whether a result that came alone is the show, so a result that is
            // surely the show has to be looked for first.
            let mut alone = None;
            for title in &titles {
                if searched
                    .iter()
                    .any(|known| normalise(known) == normalise(title))
                {
                    continue;
                }
                searched.push(title);
                let mut shows = match self.look_up(title, mode, &name, other.as_ref()).await {
                    // No more searches for now.
                    Err(EngineError::ResultShifted) if alone.is_some() => break,
                    shows => shows?,
                };
                if let [show] = &shows[..]
                    && show.anilist_id.is_none()
                    && source_ref::came_alone(show)
                {
                    alone = alone.or(shows.pop());
                    continue;
                }
                found = self.pick_known(shows, id, title).await;
                if found.is_some() {
                    break;
                }
            }
            found = found.or(alone);
        }
        let found = found.ok_or(EngineError::ResultShifted)?;
        match (id, address) {
            (Some(id), _) => {
                let replaced = database.replace_source(id, &found, address, unix_now());
                if !or_default(replaced.await)
                    && let Some(place) = self.found_since(id, address).await?
                {
                    return Ok(place);
                }
            }
            (None, Some(old)) => self.follow(old, &found).await,
            (None, None) => {}
        }
        Ok(Place {
            active: self.active()?,
            address: found.source_ref,
            id: id.or(found.anilist_id),
            manual,
            guessed: guessed && found.anilist_id.is_none(),
        })
    }

    /// The address the show has got while this caller looked for one, or waited for its turn.
    async fn found_since(
        &self,
        id: AnilistId,
        old: Option<&SourceRef>,
    ) -> Result<Option<Place>, EngineError> {
        let active = self.active()?;
        let database = &self.parts.database;
        let stored = or_default(database.source_of(id, active.provider()).await);
        Ok(stored.and_then(|row| {
            let address = address(&row, active.mode).filter(|new| Some(new) != old)?;
            Some(Place {
                active,
                address,
                id: Some(id),
                manual: row.manual,
                guessed: row.is_guess(),
            })
        }))
    }

    /// One search for a show that was not found by the user, of which there are only so many.
    /// A result that can only be `other` gets its ID.
    async fn look_up(
        &self,
        title: &str,
        mode: Mode,
        name: &str,
        other: Option<&Other>,
    ) -> Result<Vec<SourceShow>, EngineError> {
        if !self.lookups.allow(name) {
            tracing::info!("a show was searched three times within an hour, not searching again");
            return Err(EngineError::ResultShifted);
        }
        let mut shows = self.find_shows(title, mode, Some(name)).await;
        if shows.as_ref().is_err_and(source_ref::never_got_there) {
            self.lookups.give_back(name);
        }
        if let Ok(shows) = &mut shows
            && let Some(other) = other
            && let Some(show) = other.find(shows)
        {
            show.anilist_id = Some(other.id);
            self.named().insert(show.source_ref.clone(), other.id);
        }
        shows
    }

    fn named(&self) -> MutexGuard<'_, HashMap<SourceRef, AnilistId>> {
        self.named.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps what a failed run has shown about its address: it is that of the show the source
    /// named, which is the answer. Where the address was only looked up for the wanted show, that
    /// show was never there, and its title was not the wanted one's either.
    async fn learn<T>(&self, place: &Place, result: &Result<T, BridgeFailure>) -> Option<Other> {
        let Err(BridgeFailure::AnotherShow {
            anilist_id: Some(named),
            title,
        }) = result
        else {
            return None;
        };
        let SourceRefKind::Fallback {
            query,
            title: wanted,
            ..
        } = &place.address.kind
        else {
            return None;
        };
        if place.id == Some(*named) {
            return None;
        }
        let as_expected = wanted.is_empty() || fallback::same_title(wanted, title);
        let mut show = SourceShow {
            source_ref: place.address.clone(),
            title: title.clone(),
            anilist_id: Some(*named),
            local_id: None,
            mal_id: None,
        };
        if let SourceRefKind::Fallback { title: at, .. } = &mut show.source_ref.kind
            && (wanted.is_empty() || !as_expected)
        {
            at.clone_from(title);
        }
        {
            let mut known = self.named();
            known.insert(show.source_ref.clone(), *named);
            if as_expected {
                known.insert(place.address.clone(), *named);
            }
        }
        let database = &self.parts.database;
        or_default(database.remember_shows(&[show], unix_now()).await);

        let mut was_looked_up = false;
        if let Some(id) = place.id
            && as_expected
        {
            let row = or_default(database.source_of(id, &place.address.provider).await);
            was_looked_up = row.is_some_and(|row| {
                !row.is_settled() && !row.is_guess() && row.leads_to(&place.address)
            });
            if was_looked_up {
                self.forget_list(place).await;
                let forgotten = database.forget_fallback_source(id, &place.address, true);
                or_default(forgotten.await);
            }
        }
        Some(Other {
            id: *named,
            title: title.clone(),
            query: was_looked_up.then(|| query.clone()),
        })
    }

    /// What AniList calls a show, or else what the source called it when it first gave the ID.
    async fn titles_of(&self, id: AnilistId) -> Vec<String> {
        let titles = self.parts.shows.titles(id).await;
        if titles.is_empty() {
            let stub = or_default(self.parts.database.show_title(id).await);
            return Vec::from_iter(stub);
        }
        titles
    }

    /// The show among the results for a title of AniList's, which the source may write in
    /// another way.
    async fn pick_known(
        &self,
        mut shows: Vec<SourceShow>,
        id: AnilistId,
        title: &str,
    ) -> Option<SourceShow> {
        if let Some(found) = source_ref::pick(&shows, Some(id), title) {
            return Some(found);
        }
        // The source says that the others are other shows.
        shows.retain(|show| show.anilist_id.is_none());
        let titles: Vec<_> = shows.iter().map(|show| show.title.clone()).collect();
        if titles.is_empty() {
            return None;
        }
        let at = self.parts.shows.find(id, &titles).await?;
        shows.into_iter().nth(at)
    }

    /// Makes the address of a show without an AniList ID lead to where it was found.
    async fn follow(&self, old: &SourceRef, found: &SourceShow) {
        let database = &self.parts.database;
        match found.source_ref.kind {
            SourceRefKind::Fallback { .. } => {
                let moved = database.move_unmatched(old, &found.source_ref, unix_now());
                or_default(moved.await);
            }
            // The bridge has named the show, so its row can hold the old address as well.
            SourceRefKind::Bridge { .. } => {
                let known = SourceShow {
                    source_ref: old.clone(),
                    ..found.clone()
                };
                or_default(database.remember_shows(&[known], unix_now()).await);
            }
        }
    }

    /// Where to ask once more after `failure`. None when that would not help.
    async fn next_place<T>(
        &self,
        place: &Place,
        mode: Mode,
        result: &Result<T, BridgeFailure>,
    ) -> Result<Option<Place>, EngineError> {
        match result {
            Err(BridgeFailure::Mismatch) => {
                self.switch_to_fallback(&place.active).await;
                self.locate(place.id, &place.address, mode).await.map(Some)
            }
            Err(
                BridgeFailure::Error(EngineError::ResultShifted)
                | BridgeFailure::AnotherShow { .. },
            ) => {
                let other = self.learn(place, result).await;
                if let SourceRefKind::Fallback { query, .. } = &place.address.kind {
                    self.cache.forget_search(query);
                }
                // It may have been fetched from the show that is there now.
                self.forget_list(place).await;
                let database = &self.parts.database;
                let mut stored = None;
                if let Some(id) = place.id {
                    let provider = &place.address.provider;
                    let forgotten = database.forget_fallback_source(id, &place.address, false);
                    or_default(forgotten.await);
                    stored = or_default(database.source_of(id, provider).await);
                }
                let next = self
                    .search_again(place.id, stored, Some(&place.address), other, mode)
                    .await?;
                Ok((next.address != place.address).then_some(next))
            }
            _ => Ok(None),
        }
    }

    // Episodes

    async fn list_episodes(
        &self,
        wanted: Option<AnilistId>,
        show: &SourceRef,
        mode: Mode,
        refresh: bool,
    ) -> Result<Vec<EpisodeNumber>, EngineError> {
        let mut place = self.locate(wanted, show, mode).await?;
        if !refresh && let Some(episodes) = self.fresh_list(&place, mode).await {
            return released(episodes);
        }
        let started = Instant::now();
        let name = health_name(&place);
        let mut repeats = false;
        let mut result = self.episodes_at(&place, mode).await;
        match self.next_place(&place, mode, &result).await {
            Ok(Some(next)) => {
                place = next;
                result = self.episodes_at(&place, mode).await;
                self.learn(&place, &result).await;
            }
            Ok(None) => {}
            Err(error) => {
                repeats = true;
                result = Err(error.into());
            }
        }
        let episodes = self
            .finish(
                Operation::Episodes,
                &name,
                &place.active,
                started,
                result,
                repeats,
            )
            .await?;
        self.store_list(&place, mode, &episodes).await;
        Ok(episodes)
    }

    async fn episodes_at(
        &self,
        place: &Place,
        mode: Mode,
    ) -> Result<Vec<EpisodeNumber>, BridgeFailure> {
        let cancel = CancellationToken::new();
        let episodes = match (&place.address.kind, place.active.mode) {
            (SourceRefKind::Bridge { token }, EngineMode::Bridge) => {
                let bridge = self.bridge(&place.active, true).await?;
                bridge.episodes(token, mode, &cancel).await?
            }
            (kind, EngineMode::Fallback) => {
                let fallback = self.fallback(&place.active, true).await?;
                fallback
                    .episodes(result_of(place, kind)?, mode, &cancel)
                    .await?
            }
            _ => return Err(wrong_kind().into()),
        };
        Ok(released(episodes)?)
    }

    async fn fresh_list(&self, place: &Place, mode: Mode) -> Option<Vec<EpisodeNumber>> {
        let mode = place.list_mode(mode);
        if let Some(episodes) = self.cache.episodes(&place.key(), mode) {
            return Some(episodes);
        }
        let (episodes, at) = self.stored_list(place, mode).await?;
        let age = u64::try_from(unix_now() - at).ok()?;
        (age < EPISODES_KEPT.as_secs()).then_some(episodes)
    }

    async fn stored_list(
        &self,
        place: &Place,
        mode: Option<Mode>,
    ) -> Option<(Vec<EpisodeNumber>, i64)> {
        let provider = &place.address.provider;
        let database = &self.parts.database;
        or_default(database.source_episodes(place.id?, provider, mode).await)
    }

    /// An empty list is not kept: the first episode may come out any minute, and a hiccup of
    /// the source must not replace what is known.
    async fn store_list(&self, place: &Place, mode: Mode, episodes: &[EpisodeNumber]) {
        if episodes.is_empty() {
            return;
        }
        let mode = place.list_mode(mode);
        self.cache
            .put_episodes(place.key(), mode, episodes.to_vec());
        if let Some(id) = place.id {
            let database = &self.parts.database;
            let address = &place.address;
            let stored = database.put_source_episodes(id, address, mode, episodes, unix_now());
            // The user may have given the show another address while the list was fetched. A
            // database that fails is no reason to fetch it again.
            if or_default(stored.await.map(Some)) == Some(false) {
                self.cache.forget_episodes(&place.key());
            }
        }
    }

    /// The show has another address. Its lists in the database are gone already.
    pub fn forget_show(&self, id: AnilistId) {
        self.cache.forget_show(id);
    }

    async fn forget_list(&self, place: &Place) {
        self.cache.forget_episodes(&place.key());
        if let Some(id) = place.id {
            let provider = &place.address.provider;
            let database = &self.parts.database;
            or_default(database.delete_source_episodes(id, provider).await);
        }
    }

    // Links

    async fn resolve_at(
        &self,
        place: &Place,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> Result<Resolved, BridgeFailure> {
        let cancel = CancellationToken::new();
        match (&place.address.kind, place.active.mode) {
            (SourceRefKind::Bridge { token }, EngineMode::Bridge) => {
                let bridge = self.bridge(&place.active, true).await?;
                // Its age does not matter, as long as it is one of this pack: the bridge looks
                // up a number that is missing.
                let held = match self.cache.episodes(&place.key(), place.list_mode(mode)) {
                    Some(episodes) => episodes,
                    None => self
                        .stored_list(place, place.list_mode(mode))
                        .await
                        .filter(|(_, at)| *at > 0)
                        .map(|(episodes, _)| episodes)
                        .unwrap_or_default(),
                };
                let mut known = held.clone();
                let result = bridge
                    .resolve(token, episode, mode, &mut known, &cancel)
                    .await;
                if known != held {
                    self.store_list(place, mode, &known).await;
                }
                result
            }
            (kind, EngineMode::Fallback) => {
                let fallback = self.fallback(&place.active, true).await?;
                let resolved = fallback
                    .resolve(result_of(place, kind)?, episode, mode, &cancel)
                    .await?;
                if let Some(id) = place.id
                    && resolved.anilist_id == place.id
                {
                    let title = resolved.title.as_deref();
                    let database = &self.parts.database;
                    let confirmed = database.confirm_source(id, &place.address, title, unix_now());
                    or_default(confirmed.await);
                }
                Ok(resolved)
            }
            _ => Err(wrong_kind().into()),
        }
    }

    /// Gives the show of a resolved episode the ID it is known by. The first resolve of a show
    /// without one, or with one that was guessed wrong, names it. From then on it is an ordinary
    /// show, and the local IDs that lead to it are gone. `asked` is where the resolve was asked for, which `place` may have left.
    async fn identify(&self, place: &mut Place, asked: &SourceRef, resolved: &mut Resolved) {
        let database = &self.parts.database;
        let wrong = place.id.filter(|_| place.guessed);
        if let Some(named) = resolved.anilist_id
            && place.id != Some(named)
            && (place.id.is_none() || wrong.is_some())
        {
            let modes = [Mode::Sub, Mode::Dub];
            let lists = modes.map(|mode| {
                let list = self.cache.episodes(&place.key(), place.list_mode(mode));
                (mode, list.unwrap_or_default())
            });
            self.cache.forget_episodes(&place.key());
            let mut show = SourceShow {
                source_ref: place.address.clone(),
                title: resolved.title.clone().unwrap_or_default(),
                anilist_id: resolved.anilist_id,
                local_id: None,
                mal_id: None,
            };
            if let SourceRefKind::Fallback { title, .. } = &mut show.source_ref.kind {
                if title.is_empty() {
                    title.clone_from(&show.title);
                } else {
                    // As the menu writes it, which is what a search is compared with.
                    show.title.clone_from(title);
                }
            }
            match wrong {
                Some(from) => self.correct(from, named, show).await,
                None => or_default(database.remember_shows(&[show], unix_now()).await),
            }
            place.id = Some(named);
            place.guessed = false;
            for (mode, list) in lists {
                self.store_list(place, mode, &list).await;
            }
        }
        if place.id.is_some() {
            for address in [asked, &place.address] {
                or_default(database.delete_unmatched(address).await);
            }
        }
        // The user may have matched this address to another ID on purpose.
        resolved.anilist_id = place.id;
    }

    /// Goes on to its end when the caller gives up: the user may stop playing meanwhile.
    async fn correct(&self, from: AnilistId, to: AnilistId, show: SourceShow) {
        let shows = self.parts.shows.clone();
        let correction = tokio::spawn(async move { shows.correct(from, to, &show).await });
        if let Err(error) = correction.await {
            tracing::error!(%error, "a wrong match was not corrected");
        }
    }

    // Self-test

    async fn step<T>(
        steps: &mut Vec<HealthStep>,
        operation: Operation,
        run: impl Future<Output = Result<T, EngineError>>,
    ) -> Option<T> {
        let started = Instant::now();
        let result = run.await;
        let (outcome, value) = match result {
            Ok(value) => (StepOutcome::Passed, Some(value)),
            Err(error) => (StepOutcome::Failed(error), None),
        };
        steps.push(HealthStep {
            operation,
            outcome,
            took: started.elapsed(),
        });
        value
    }

    /// An untested pack brings none, and is then of the provider this build knows.
    fn selftest_title<'a>(&'a self, active: &'a Active) -> &'a str {
        let known = &active.trust.packs;
        known
            .iter()
            .find(|pack| pack.id == active.pack.info.id)
            .map_or(&self.parts.bundled.selftest_title, |pack| {
                &pack.selftest_title
            })
    }

    /// Stops at the first step that fails.
    async fn test_steps(&self, steps: &mut Vec<HealthStep>) -> Option<()> {
        let show = Self::step(steps, Operation::Search, async {
            let active = self.active()?;
            let title = self.selftest_title(&active);
            let shows = self.find_shows(title, Mode::Sub, Some(title)).await?;
            let first = shows.into_iter().next();
            first.ok_or_else(|| missing("show"))
        })
        .await?;
        let episode = Self::step(steps, Operation::Episodes, async {
            let list = self.list_episodes(show.anilist_id, &show.source_ref, Mode::Sub, true);
            list.await?
                .into_iter()
                .next()
                .ok_or_else(|| missing("episode"))
        })
        .await?;
        Self::step(steps, Operation::Resolve, async {
            let resolved = self
                .resolve(show.anilist_id, &show.source_ref, &episode, Mode::Sub)
                .await?;
            let playable = resolved
                .links
                .iter()
                .any(|link| link.url.starts_with("http"));
            playable.then_some(()).ok_or_else(|| missing("link"))
        })
        .await
    }
}

#[async_trait]
impl Engine for EngineService {
    async fn source_ref(&self, show: WantedShow, mode: Mode) -> Result<SourceRef, EngineError> {
        let database = &self.parts.database;
        match show {
            WantedShow::Local(id) => {
                let address = or_default(database.unmatched_show(id).await);
                address.ok_or(EngineError::ResultShifted)
            }
            WantedShow::Anilist(id) => {
                let active = self.active()?;
                let stored = or_default(database.source_of(id, active.provider()).await);
                match stored.as_ref().and_then(|row| address(row, active.mode)) {
                    Some(address) => Ok(address),
                    None => Ok(self
                        .search_again(Some(id), stored, None, None, mode)
                        .await?
                        .address),
                }
            }
        }
    }

    async fn search(&self, query: &str, opts: SearchOpts) -> Result<Vec<SourceShow>, EngineError> {
        let shows = self.find_shows(query, opts.mode, None).await?;
        Ok(if opts.exact {
            exact_matches(query, shows)
        } else {
            shows
        })
    }

    async fn episodes(
        &self,
        wanted: Option<AnilistId>,
        show: &SourceRef,
        mode: Mode,
    ) -> Result<Vec<EpisodeNumber>, EngineError> {
        self.list_episodes(wanted, show, mode, false).await
    }

    async fn refresh_episodes(
        &self,
        wanted: Option<AnilistId>,
        show: &SourceRef,
        mode: Mode,
    ) -> Result<Vec<EpisodeNumber>, EngineError> {
        self.list_episodes(wanted, show, mode, true).await
    }

    async fn resolve(
        &self,
        wanted: Option<AnilistId>,
        show: &SourceRef,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> Result<Resolved, EngineError> {
        if !is_episode(&episode.0) {
            return Err(EngineError::InvalidEpisode);
        }
        let mut place = self.locate(wanted, show, mode).await?;
        let started = Instant::now();
        let name = health_name(&place);
        let mut repeats = false;
        let mut result = self.resolve_at(&place, episode, mode).await;
        match self.next_place(&place, mode, &result).await {
            Ok(Some(next)) => {
                place = next;
                result = self.resolve_at(&place, episode, mode).await;
                self.learn(&place, &result).await;
            }
            Ok(None) => {}
            Err(error) => {
                repeats = true;
                result = Err(error.into());
            }
        }
        if place.active.mode == EngineMode::Fallback
            && matches!(
                result,
                Err(BridgeFailure::Error(
                    EngineError::InvalidEpisode | EngineError::EpisodeNotReleased
                ))
            )
        {
            self.forget_list(&place).await;
        }
        if let Ok(resolved) = &mut result {
            link_choice::only_web(&mut resolved.links);
            if resolved.links.is_empty() {
                result = Err(EngineError::NoValidSources.into());
            } else {
                self.identify(&mut place, show, resolved).await;
            }
        }
        self.finish(
            Operation::Resolve,
            &name,
            &place.active,
            started,
            result,
            repeats,
        )
        .await
    }

    async fn self_test(&self) -> EngineHealth {
        let mut steps = Vec::new();
        self.test_steps(&mut steps).await;
        EngineHealth {
            mode: self.status().mode,
            steps,
        }
    }

    fn status(&self) -> EngineStatus {
        self.status.borrow().clone()
    }
}

fn search_key(active: &Active, query: &str, mode: Mode) -> SearchKey {
    SearchKey {
        provider: active.provider().to_owned(),
        engine_mode: active.mode,
        // As the addresses of its results hold it.
        query: match active.mode {
            EngineMode::Bridge => query,
            EngineMode::Fallback => bare_query(query),
        }
        .to_owned(),
        mode: active.request_mode(mode),
    }
}

fn address(row: &StoredSource, mode: EngineMode) -> Option<SourceRef> {
    match mode {
        EngineMode::Bridge => row.bridge(),
        EngineMode::Fallback => row.fallback(),
    }
}

/// One show has one name, whichever address it is asked for at. Its searches use it too.
fn health_name(place: &Place) -> String {
    match (&place.id, &place.address.kind) {
        (Some(id), _) => id.0.to_string(),
        (None, SourceRefKind::Bridge { token }) => token.clone(),
        (None, SourceRefKind::Fallback { title, .. }) if !title.is_empty() => title.clone(),
        (None, SourceRefKind::Fallback { query, index, .. }) => format!("{index} {query}"),
    }
}

fn result_of<'a>(
    place: &Place,
    kind: &'a SourceRefKind,
) -> Result<fallback::Place<'a>, EngineError> {
    match kind {
        SourceRefKind::Fallback {
            query,
            index,
            title,
        } => Ok(fallback::Place {
            query,
            index: *index,
            title,
            // The user may have chosen another show on purpose, and a guess is what this run is
            // to find out about.
            id: place.id.filter(|_| !place.manual && !place.guessed),
        }),
        SourceRefKind::Bridge { .. } => Err(wrong_kind()),
    }
}

/// Whether an operation that ended like this has got something from the source, a refusal of
/// its protection aside.
fn is_an_answer(error: &EngineError) -> bool {
    if error.is_outage() {
        return false;
    }
    matches!(
        error,
        EngineError::HttpStatus { .. }
            | EngineError::NoEpisodes
            | EngineError::NoSources { .. }
            | EngineError::NoValidSources
            | EngineError::EpisodeNotReleased
            | EngineError::InvalidEpisode
            | EngineError::ResultShifted
            | EngineError::ParseFailed { .. }
            | EngineError::UpstreamFailed { .. }
    )
}

fn missing(what: &str) -> EngineError {
    EngineError::ParseFailed {
        detail: format!("the self-test found no {what}"),
    }
}

/// Only when the mode changes between finding the address and using it.
fn wrong_kind() -> EngineError {
    EngineError::internal(&"the address belongs to the other engine mode")
}

/// Fallback mode reports a show without episodes, the bridge gives an empty list.
fn released(episodes: Vec<EpisodeNumber>) -> Result<Vec<EpisodeNumber>, EngineError> {
    if episodes.is_empty() {
        Err(EngineError::NoEpisodes)
    } else {
        Ok(episodes)
    }
}

/// Removes what earlier runs left in the scratch folder.
async fn empty(folder: &Path) -> Result<(), EngineError> {
    let folder = folder.to_owned();
    blocking(move || {
        let removed = match std::fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => std::fs::create_dir_all(&folder),
        };
        removed.map_err(|error| EngineError::internal(&error))
    })
    .await
}
