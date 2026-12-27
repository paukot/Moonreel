// SPDX-License-Identifier: GPL-3.0-or-later

//! Keeps the signed list and the engine packs up to date (docs/12-updates.md, Engine packs).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use moonreel_common::error::{CommandError, ErrorParam};
use moonreel_common::http::{Connection, HttpClient};
use moonreel_common::pack::{PackInfo, PackList, PackOrigin, Verdict};
use moonreel_common::time::unix_now;
use moonreel_common::toast::{Toast, ToastLevel};
use moonreel_storage::settings::SettingsStore;
use moonreel_storage::{Database, ManifestRow, PackRow, StorageError, StoredPack};
use serde_json::{Value, json};
use tokio::sync::{Notify, mpsc, watch};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::download::{DownloadError, Progress, Verified, download};
use crate::error::UpdatesError;
use crate::fetch::{FetchError, fetch_bounded};
use crate::manifest::{EntryState, Message, PackEntry, ToolEntry, UNTESTED};
use crate::packs::Packs;
use crate::select::{Asked, Bundled, Installed, Listed, Step, Untested, World};
use crate::status::{EnginePack, EnginePacks, NeedsApp, PackOffer, PackState};
use crate::verify::{Keys, SignedList};
use crate::version::AppVersion;

mod hatch;

/// Where the list is, tried in this order. It is signed, so a place needs no trust.
pub const PLACES: [&str; 1] =
    ["https://raw.githubusercontent.com/paukot/Moonreel/engine/engine-manifest.signed"];

const LARGEST_LIST: u64 = 1024 * 1024;
/// For each place.
const LONGEST: Duration = Duration::from_secs(30);
/// How long a check counts as recent, and how long an unclear test rests while the user goes
/// on using the source.
const RECENT: Duration = Duration::from_secs(60 * 60);
/// More than any run needs: each step can happen once or twice.
const MOST_STEPS: usize = 12;

const PIN: &str = "engine.pinned_pack";

/// The lowest number a list may have for this build, for an installation that has seen none.
pub fn lowest_sequence() -> u64 {
    // The build script has read it as a number.
    env!("MOONREEL_MANIFEST_MIN_SEQUENCE").parse().unwrap_or(0)
}

/// Something the user does lets Moonreel ask the source for a test. Only this module makes
/// one, and never for a timer (docs/17-decisions.md, G40).
#[derive(Debug)]
pub struct UserAct(());

impl UserAct {
    fn of(asked: &Asked) -> Option<Self> {
        asked.is_by_the_user().then_some(Self(()))
    }
}

/// How the test of a pack ended.
#[derive(Debug, Clone, PartialEq)]
pub struct Tested {
    pub verdict: Verdict,
    /// Unless it passed: where it stopped, and why.
    pub stopped: Option<Stopped>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stopped {
    /// "search", "episodes" or "resolve".
    pub step: String,
    pub error: CommandError,
}

/// The engine, as far as packs go. It alone marks which one is active.
#[async_trait]
pub trait Engine: Send + Sync {
    /// What it may run from now on, besides the pack of this build. The active pack stays
    /// until another one is chosen.
    fn set_list(&self, list: PackList);
    /// The pack it runs.
    fn active(&self) -> Option<String>;
    /// Switches to an installed pack, or stops running any. A pack that cannot be used is not
    /// taken, and [`Engine::active`] still names the one before. `passed`: its test has just
    /// shown that the source works with it.
    async fn use_pack(&self, id: Option<&str>, passed: bool);
    /// Asks the source with an installed pack, beside the active one.
    async fn test(&self, id: &str, by: UserAct) -> Tested;
    /// Changes whenever the source has answered something the user did, with whatever it said.
    fn source_used(&self) -> watch::Receiver<()>;
    /// Whether the source seems to have changed.
    fn banner(&self) -> watch::Receiver<bool>;
}

/// What the user has to be told.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Toast(Toast),
    /// A pack that waits for a click.
    Available(PackOffer),
    Messages(Vec<Message>),
}

pub type Changes = mpsc::UnboundedReceiver<Change>;

/// The signed list, and how the last attempt to get one ended.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListState {
    pub list: Option<Arc<SignedList>>,
    /// None until the first attempt of this run has ended, and always in a build without keys.
    pub last: Option<Result<(), CommandError>>,
    /// When an attempt last got a list, also one with nothing new.
    got_at: Option<Instant>,
}

/// What the host gives this module.
pub struct UpdatesParts {
    pub database: Database,
    pub settings: Arc<SettingsStore>,
    /// `<data>/engine/packs`.
    pub packs: PathBuf,
    pub bundled: Bundled,
    pub app: AppVersion,
    pub keys: Keys,
    /// Usually [`PLACES`].
    pub places: Vec<String>,
    /// Usually [`lowest_sequence`].
    pub lowest_sequence: u64,
    /// Where an unchecked script may come from, usually [`UPSTREAM`]. Without it there is none.
    ///
    /// [`UPSTREAM`]: crate::UPSTREAM
    pub upstream: Option<String>,
    pub http: Option<HttpClient>,
}

/// A test that runs until this is dropped, also when its caller has gone.
#[must_use]
pub struct Testing<'a> {
    updates: &'a Updates,
    pack: String,
}

impl Drop for Testing<'_> {
    fn drop(&mut self) {
        let mut testing = lock(&self.updates.testing);
        if let Some(place) = testing.iter().position(|pack| *pack == self.pack) {
            testing.swap_remove(place);
        }
        drop(testing);
        self.updates.packs_changed.send_replace(());
    }
}

pub struct Updates {
    database: Database,
    settings: Arc<SettingsStore>,
    packs: Packs,
    bundled: Bundled,
    app: AppVersion,
    keys: Keys,
    places: Vec<String>,
    lowest_sequence: u64,
    connection: Connection,
    engine: OnceLock<Arc<dyn Engine>>,
    /// Held during every change of a pack, of the choice between them and of the list.
    changing: tokio::sync::Mutex<()>,
    list: watch::Sender<ListState>,
    /// The pack the user was last told about, so that no check repeats it.
    offered: Mutex<Option<String>>,
    /// The active pack that the list has taken back and that nothing has replaced yet. That can
    /// take a click or another check.
    withdrawn: Mutex<Option<String>>,
    upstream: Option<String>,
    hatch: Mutex<hatch::Hatch>,
    /// The packs whose test runs now.
    testing: Mutex<Vec<String>>,
    packs_changed: watch::Sender<()>,
    settings_changed: Notify,
    changes: mpsc::UnboundedSender<Change>,
}

impl Updates {
    /// Reads the stored list and checks its signature again. Contacts nothing.
    pub async fn open(parts: UpdatesParts) -> (Arc<Self>, Changes) {
        let (changes, told) = mpsc::unbounded_channel();
        let packs = Packs(parts.packs);
        if let Err(error) = packs.clear_staging().await {
            tracing::warn!(%error, "an unfinished pack could not be removed");
        }
        // Without a row nobody accepted it, or its removal was cut off.
        if let Ok(rows) = parts.database.packs().await {
            let known = rows.into_iter().map(|row| row.pack.id).collect();
            if let Err(error) = packs.clear_unknown(UNTESTED, known).await {
                tracing::warn!(%error, "an untested pack could not be removed");
            }
        }
        let stored = parts.database.engine_manifest().await;
        let list = or_default(stored).and_then(|row| {
            // Its number counted when it was fetched. The lowest one of a newer build does not
            // take away what this installation has accepted.
            let list = parts.keys.open(&row.signed).map(Arc::new);
            // Signed by a key that this build has given up, for one.
            list.inspect_err(|error| tracing::warn!(%error, "the stored list does not count"))
                .ok()
        });
        // The engine writes it only with its first use, and a test result needs a row before.
        or_default(parts.database.add_pack(&row(&parts.bundled.info)).await);
        let updates = Self {
            database: parts.database,
            settings: parts.settings,
            packs,
            bundled: parts.bundled,
            app: parts.app,
            keys: parts.keys,
            places: parts.places,
            lowest_sequence: parts.lowest_sequence,
            connection: Connection::new(parts.http),
            engine: OnceLock::new(),
            changing: tokio::sync::Mutex::default(),
            list: watch::Sender::new(ListState {
                list,
                ..ListState::default()
            }),
            offered: Mutex::default(),
            withdrawn: Mutex::default(),
            upstream: parts.upstream,
            hatch: Mutex::default(),
            testing: Mutex::default(),
            packs_changed: watch::Sender::new(()),
            settings_changed: Notify::new(),
            changes,
        };
        (Arc::new(updates), told)
    }

    /// The engine starts with [`Updates::for_engine`], so it comes after this module.
    pub fn join(&self, engine: Arc<dyn Engine>) {
        // Only ever called once, by the start.
        let _ = self.engine.set(engine);
    }

    pub fn for_engine(&self) -> PackList {
        self.signed_list()
            .map(|list| list.manifest.for_engine(self.app))
            .unwrap_or_default()
    }

    /// False for a build without keys, which never has a list.
    pub fn trusts_a_list(&self) -> bool {
        !self.keys.is_empty()
    }

    /// Downloads the file of a tool of the list into `folder`. As large as it is, only a server
    /// that stops sending is given up.
    pub async fn fetch_tool(
        &self,
        tool: &ToolEntry,
        folder: &Path,
        progress: impl Fn(Progress) + Send + Sync,
        cancel: &CancellationToken,
    ) -> Result<Verified, DownloadError> {
        let unreachable = |why: String| DownloadError::Unreachable(why);
        let http = self
            .connection
            .client()
            .ok_or_else(|| unreachable("no usable connection".into()))?
            .also_allowing(&tool.file.hosts())
            .map_err(|error| unreachable(error.to_string()))?;
        download(&http, &tool.file, folder, None, progress, cancel).await
    }

    /// The list now, and every attempt to get a newer one.
    pub fn list(&self) -> watch::Receiver<ListState> {
        self.list.subscribe()
    }

    /// Changes whenever [`Updates::packs`] may say something else.
    pub fn packs_changed(&self) -> watch::Receiver<()> {
        self.packs_changed.subscribe()
    }

    /// The messages of the project that count now.
    pub fn messages(&self) -> Vec<Message> {
        self.signed_list()
            .map(|list| list.manifest.messages(self.app, unix_now()))
            .unwrap_or_default()
    }

    /// Takes the setting `network.proxy` from the next request on.
    pub fn set_client(&self, http: Option<HttpClient>) {
        self.connection.set(http);
    }

    /// To be called when a setting has changed.
    pub fn settings_changed(&self) {
        self.settings_changed.notify_one();
    }

    /// Checks at once and then at each interval, and looks at the packs again when the user has
    /// used the source and when the health banner comes up. Ends only when it is dropped.
    pub async fn run(&self) {
        let Some(engine) = self.engine.get() else {
            return;
        };
        if self.keys.is_empty() {
            tracing::info!("this build trusts no engine manifest and asks for none");
        }
        let (mut used, mut banner) = (engine.source_used(), engine.banner());
        let mut by_itself = self.installs_by_itself();
        let mut last = Instant::now();
        self.check_quietly().await;
        loop {
            let hours = u64::from(self.settings.current().engine_manifest_interval_h);
            let next = last + Duration::from_secs(hours * 60 * 60);
            let asked = tokio::select! {
                () = tokio::time::sleep_until(next) => {
                    last = Instant::now();
                    self.check_quietly().await;
                    continue;
                }
                () = self.settings_changed.notified() => {
                    if by_itself == self.installs_by_itself() {
                        continue;
                    }
                    by_itself = !by_itself;
                    Asked::Timer
                }
                Ok(()) = used.changed() => Asked::SourceInUse,
                Ok(()) = banner.changed() => {
                    if !*banner.borrow_and_update() {
                        continue;
                    }
                    Asked::Banner
                }
            };
            let _changing = self.changing.lock().await;
            quietly(self.settle(&asked, Run::default()).await);
        }
    }

    /// Whether new packs are installed without being asked for. Not before the first run is
    /// over: nothing is downloaded there without a click (docs/02, First-run setup). A condition
    /// besides these belongs here; [`Updates::settings_changed`] makes [`Updates::run`] look
    /// again.
    fn installs_by_itself(&self) -> bool {
        self.settings.current().engine_auto_update && self.settings.internal().setup_completed
    }

    async fn check_quietly(&self) {
        quietly(self.check(Asked::Timer).await);
    }

    /// Gets the list and does what follows from it.
    pub async fn check(&self, asked: Asked) -> Result<(), UpdatesError> {
        let refreshed = self.refresh(asked.is_by_the_user()).await;
        let _changing = self.changing.lock().await;
        // What an older list says still counts.
        let settled = self.settle(&asked, Run::default()).await;
        refreshed.and(settled)
    }

    /// Gets the list and nothing else: no pack is installed, tested or changed.
    pub async fn refresh_list(&self) -> Result<(), UpdatesError> {
        self.refresh(true).await
    }

    /// Installs the newest pack, tests it and switches to it if that is the better one. An older
    /// one would be deleted again at once: [`Updates::use_pack`] installs and keeps it. A pin on
    /// another pack goes, for this is the user's later word, but only once this pack is there.
    pub async fn install(&self, id: &str) -> Result<(), UpdatesError> {
        let refreshed = self.refresh(true).await;
        let _changing = self.changing.lock().await;
        let asked = Asked::Install(id.into());
        let mut run = Run::default();
        let installed = match refreshed {
            Err(error) if self.signed_list().is_none() => Err(error),
            _ => match self.check_newest(id, &asked).await {
                Ok(()) => {
                    run.tried_install = true;
                    self.install_over_the_pin(id).await
                }
                Err(error) => Err(error),
            },
        };
        // The list may have withdrawn the active pack, whatever became of this one.
        let settled = self.settle(&asked, run).await;
        installed.and(settled)
    }

    async fn install_over_the_pin(&self, id: &str) -> Result<(), UpdatesError> {
        self.put_in_place(id).await?;
        let pin = self.settings.current().engine_pinned_pack.clone();
        if pin.is_some_and(|pin| pin != id) {
            self.set_pin(None).await?;
        }
        Ok(())
    }

    async fn check_newest(&self, id: &str, asked: &Asked) -> Result<(), UpdatesError> {
        self.entry(id)?;
        let world = self.world(asked, Run::default()).await;
        match world.candidate() {
            Some(newest) if newest.id == id => Ok(()),
            _ => Err(UpdatesError::PackNotNewest(id.into())),
        }
    }

    /// Pins a pack and uses it, without a test: it is the user's word. None takes the pin away
    /// and goes back to the newest.
    pub async fn use_pack(&self, id: Option<&str>) -> Result<(), UpdatesError> {
        let Some(id) = id else {
            return self.unpin(true).await;
        };
        let _changing = self.changing.lock().await;
        self.put_in_place(id).await?;
        let before = self.settings.current().engine_pinned_pack.clone();
        self.set_pin(Some(id)).await?;
        self.settle(&Asked::Timer, Run::default()).await?;
        if self.active().as_deref() == Some(id) {
            return Ok(());
        }
        self.set_pin(before.as_deref()).await?;
        Err(UpdatesError::PackInstallFailed {
            pack: id.into(),
            detail: "the engine could not use it".into(),
        })
    }

    /// Takes the pin away and looks for the newest pack. It waits for a change that is under way,
    /// so a pin which that one writes goes too, and a choice made later comes after it. Without
    /// `look_anyway` the look follows only where there was a pin to take.
    pub async fn unpin(&self, look_anyway: bool) -> Result<(), UpdatesError> {
        let pinned = {
            let _changing = self.changing.lock().await;
            let pinned = self.settings.current().engine_pinned_pack.is_some();
            if pinned {
                self.set_pin(None).await?;
            }
            pinned
        };
        if look_anyway || pinned {
            quietly(self.check(Asked::Click).await);
        }
        Ok(())
    }

    /// Deletes an installed pack, but none that is needed or would come straight back. An untested
    /// one can always go; the best checked one takes its place.
    pub async fn remove(&self, id: &str) -> Result<(), UpdatesError> {
        let _changing = self.changing.lock().await;
        let rows = self.database.packs().await?;
        if !rows.iter().any(|row| row.pack.id == id) {
            return Err(UpdatesError::PackUnknown(id.into()));
        }
        let world = self.world(&Asked::Timer, Run::default()).await;
        if !is_removable(&world, id) {
            return Err(UpdatesError::PackInUse(id.into()));
        }
        if self.active().as_deref() == Some(id) {
            // An untested one. Whatever takes its place is already here: nobody is asked.
            let leaving = Run {
                leaves_untested: true,
                ..Run::default()
            };
            self.settle(&Asked::Banner, leaving).await?;
            if self.active().as_deref() == Some(id) {
                return Err(UpdatesError::PackInUse(id.into()));
            }
        }
        self.delete(id).await?;
        self.packs_changed.send_replace(());
        Ok(())
    }

    /// What the page shows.
    pub async fn packs(&self) -> Result<EnginePacks, UpdatesError> {
        let rows = self.database.packs().await?;
        let world = self.world(&Asked::Timer, Run::default()).await;
        let state = self.list.borrow().clone();
        let manifest = state.list.as_ref().map(|list| &list.manifest);

        let mut packs: Vec<EnginePack> = rows
            .iter()
            .map(|row| EnginePack {
                id: row.pack.id.clone(),
                ani_cli_version: row.pack.ani_cli_version.clone(),
                origin: PackOrigin::named(&row.pack.origin).unwrap_or(PackOrigin::Untested),
                state: PackState::Unlisted,
                released_at: None,
                installed: true,
                active: world.active.as_ref() == Some(&row.pack.id),
                pinned: world.pin.as_ref() == Some(&row.pack.id),
                test: row.test_result.as_deref().and_then(Verdict::named),
                tested_at: row.tested_at,
                activated_at: row.activated_at,
                removable: is_removable(&world, &row.pack.id),
            })
            .collect();
        for entry in manifest.iter().flat_map(|manifest| &manifest.packs) {
            let is_there = packs.iter().any(|pack| pack.id == entry.id);
            if !is_there && entry.state != EntryState::Revoked && entry.apps.fits(self.app) {
                packs.push(EnginePack {
                    id: entry.id.clone(),
                    ani_cli_version: entry.ani_cli_version.clone(),
                    origin: PackOrigin::Signed,
                    state: entry.state.into(),
                    released_at: None,
                    installed: false,
                    active: false,
                    pinned: world.pin.as_ref() == Some(&entry.id),
                    test: None,
                    tested_at: None,
                    activated_at: None,
                    removable: false,
                });
            }
        }
        for pack in &mut packs {
            if let Some(entry) = manifest.and_then(|manifest| manifest.pack(&pack.id)) {
                pack.state = entry.state.into();
                pack.released_at = Some(entry.released_at);
            } else if manifest.is_some_and(|manifest| manifest.is_revoked(&pack.id)) {
                pack.state = PackState::Revoked;
            }
            if pack.id == self.bundled.info.id {
                pack.released_at = Some(self.bundled.released_at);
            }
        }
        packs.sort_by(|a, b| (b.released_at, &b.id).cmp(&(a.released_at, &a.id)));

        Ok(EnginePacks {
            works: world.works,
            testing: lock(&self.testing).clone(),
            can_check: !self.keys.is_empty(),
            packs,
            checked_at: self.settings.internal().last_manifest_check,
            checked_recently: matches!(state.last, Some(Ok(())))
                && state.got_at.is_some_and(|at| at.elapsed() < RECENT),
            check_error: state.last.and_then(Result::err),
            list_date: manifest.map(|manifest| manifest.generated_at),
            available: world.waiting().map(|entry| self.offer_of(&entry.id)),
            needs_app: self.needs_app(&world),
        })
    }

    /// The newest pack, when it is newer than whatever this version of the app can run.
    fn needs_app(&self, world: &World) -> Option<NeedsApp> {
        let list = self.signed_list()?;
        let newest = list
            .manifest
            .packs
            .iter()
            .filter(|entry| entry.state == EntryState::Current)
            .filter(|entry| entry.apps.min.is_some_and(|min| self.app < min))
            .max_by_key(|entry| entry.released_at)?;
        let is_newer = world
            .candidate()
            .is_none_or(|entry| entry.released_at < newest.released_at);
        is_newer.then(|| NeedsApp {
            pack: newest.id.clone(),
            version: newest
                .apps
                .min
                .map(|min| min.to_string())
                .unwrap_or_default(),
        })
    }

    // The list

    fn signed_list(&self) -> Option<Arc<SignedList>> {
        self.list.borrow().list.clone()
    }

    /// `every_place`: the first place can be held back by whoever controls it, so a click asks
    /// the others too and takes the newest list there is.
    async fn refresh(&self, every_place: bool) -> Result<(), UpdatesError> {
        if self.keys.is_empty() {
            // Nobody was asked, so there is no attempt to record: this is how such a build is.
            return Err(UpdatesError::ManifestUnreachable(
                "this build trusts none".into(),
            ));
        }
        let found = self.look_around(every_place).await;
        let _changing = self.changing.lock().await;
        let result = match found {
            Ok(Some((list, signed))) => self.accept(list, signed).await,
            Ok(None) => Ok(()),
            Err(error) => Err(error),
        };
        if !matches!(result, Err(UpdatesError::ManifestUnreachable(_))) {
            let now = json!(unix_now());
            or_default(self.settings.set("engine.last_manifest_check", &now).await);
        }
        // Told to whoever waits for the list; the caller gets the error itself.
        let last = result.as_ref().copied().map_err(UpdatesError::to_command);
        self.list.send_modify(|state| {
            if last.is_ok() {
                state.got_at = Some(Instant::now());
            }
            state.last = Some(last);
        });
        self.packs_changed.send_replace(());
        result
    }

    /// The newest list of the places, or None when none is newer than the one in use.
    async fn look_around(
        &self,
        every_place: bool,
    ) -> Result<Option<(SignedList, Vec<u8>)>, UpdatesError> {
        let unreachable = |why: &str| UpdatesError::ManifestUnreachable(why.into());
        let http = self
            .connection
            .client()
            .ok_or_else(|| unreachable("no usable connection"))?;
        let kept = self.signed_list();
        let mut best: Option<(SignedList, Vec<u8>)> = None;
        let mut answered = false;
        let mut worst = unreachable("there is none");
        for place in &self.places {
            let found = self.ask(&http, place).await.and_then(|(list, signed)| {
                let is_new = list.replaces(kept.as_deref(), self.lowest_sequence)?;
                Ok((is_new, list, signed))
            });
            match found {
                Ok((is_new, list, signed)) => {
                    answered = true;
                    let beats = |(best, _): &(SignedList, Vec<u8>)| {
                        matches!(list.replaces(Some(best), self.lowest_sequence), Ok(true))
                    };
                    if is_new && best.as_ref().is_none_or(beats) {
                        best = Some((list, signed));
                    }
                    if !every_place {
                        break;
                    }
                }
                Err(error) => {
                    tracing::info!(%error, "a place gave no usable engine manifest");
                    if matches!(worst, UpdatesError::ManifestUnreachable(_)) {
                        worst = error;
                    }
                }
            }
        }
        if answered { Ok(best) } else { Err(worst) }
    }

    async fn ask(
        &self,
        http: &HttpClient,
        place: &str,
    ) -> Result<(SignedList, Vec<u8>), UpdatesError> {
        let cancel = CancellationToken::new();
        let fetched = fetch_bounded(http, place, LARGEST_LIST, LONGEST, &cancel)
            .await
            .map_err(|error| match error {
                FetchError::TooLarge(_) => UpdatesError::ManifestUnsupported(error.to_string()),
                error => UpdatesError::ManifestUnreachable(error.to_string()),
            })?;
        let list = self.keys.open(&fetched.bytes)?;
        Ok((list, fetched.bytes))
    }

    async fn accept(&self, list: SignedList, signed: Vec<u8>) -> Result<(), UpdatesError> {
        // Another check may have been faster.
        if !list.replaces(self.signed_list().as_deref(), self.lowest_sequence)? {
            return Ok(());
        }
        let sequence = list.manifest.sequence;
        self.database
            .put_engine_manifest(&ManifestRow {
                signed,
                sequence: i64::try_from(sequence).unwrap_or(i64::MAX),
                signed_by: list.signed_by.name().into(),
                accepted_at: unix_now(),
            })
            .await?;
        tracing::info!(
            sequence,
            signed_by = list.signed_by.name(),
            "a new engine manifest"
        );
        let before = self.messages();
        self.list
            .send_modify(|state| state.list = Some(Arc::new(list)));
        if let Some(engine) = self.engine.get() {
            engine.set_list(self.for_engine());
        }
        let messages = self.messages();
        if messages != before {
            self.tell(Change::Messages(messages));
        }
        Ok(())
    }

    // The packs. Everything below needs `changing`.

    /// Goes step by step until there is nothing left to do. The error is that of an
    /// installation that failed on the way.
    async fn settle(&self, asked: &Asked, mut run: Run) -> Result<(), UpdatesError> {
        let Some(engine) = self.engine.get() else {
            return Ok(());
        };
        let mut result = Ok(());
        for _ in 0..MOST_STEPS {
            let world = self.world(asked, run.clone()).await;
            match world.next() {
                Step::Rest => break,
                Step::Stop => {
                    tracing::error!("no installed engine pack may run");
                    *lock(&self.withdrawn) = world.withdrawn().cloned();
                    // Nothing plays without it now, so it is worth telling again.
                    *lock(&self.offered) = None;
                    engine.use_pack(None, false).await;
                }
                Step::Offer(id) => {
                    self.offer(&id);
                    break;
                }
                Step::Unpin(id) => {
                    self.set_pin(None).await?;
                    self.toast("updates.pin_removed", ToastLevel::Info, &id)
                        .await;
                }
                Step::Activate(id) => {
                    engine.use_pack(Some(&id), false).await;
                    if engine.active().as_ref() != Some(&id) {
                        run.refused.insert(id);
                    } else {
                        let stopped = lock(&self.withdrawn).take();
                        let withdrawn = world.withdrawn().cloned().or(stopped);
                        // A later list can have given it back.
                        if let Some(withdrawn) = withdrawn.filter(|withdrawn| *withdrawn != id) {
                            self.toast("updates.pack_withdrawn", ToastLevel::Warning, &withdrawn)
                                .await;
                        }
                    }
                }
                Step::Update(id) => {
                    let test = world.installed.iter().find(|pack| pack.id == id);
                    // An older result chose it, but does not show that the source works now.
                    let passed =
                        run.tested && test.and_then(|pack| pack.test) == Some(Verdict::Passed);
                    engine.use_pack(Some(&id), passed).await;
                    if engine.active().as_ref() == Some(&id) {
                        self.forget_other_providers(&id).await;
                        self.toast("updates.engine_updated", ToastLevel::Success, &id)
                            .await;
                    } else {
                        run.refused.insert(id);
                    }
                }
                Step::Install(id) => {
                    run.tried_install = true;
                    match self.put_in_place(&id).await {
                        Ok(()) => {
                            run.refused.remove(&id);
                        }
                        Err(error) => {
                            tracing::warn!(%error, "an engine pack was not installed");
                            result = Err(error);
                        }
                    }
                }
                Step::Test(id) => {
                    let Some(act) = UserAct::of(asked) else {
                        break;
                    };
                    run.tested = true;
                    // First of all: a result that cannot be kept would be asked for again behind
                    // each use of the source.
                    let begun = Verdict::Unclear.name();
                    let _testing = self.begin_test(&id);
                    self.database.set_pack_test(&id, begun, unix_now()).await?;
                    let tested = engine.test(&id, act).await;
                    let (verdict, stopped) = (tested.verdict, tested.stopped);
                    tracing::info!(pack = %id, ?verdict, ?stopped, "an engine pack was tested");
                    self.database
                        .set_pack_test(&id, verdict.name(), unix_now())
                        .await?;
                }
            }
        }
        for id in self.world(asked, run).await.obsolete() {
            tracing::info!(pack = %id, "removing an engine pack that is not needed any more");
            quietly(self.delete(&id).await);
        }
        self.clear_untested().await;
        self.packs_changed.send_replace(());
        result
    }

    /// Chooses among the installed packs again, and repairs the one of this build. Asks nobody.
    pub async fn choose_again(&self) -> Result<(), UpdatesError> {
        let _changing = self.changing.lock().await;
        self.settle(&Asked::Banner, Run::default()).await
    }

    /// To be held while a test of this pack runs, so that every page can say so.
    pub fn begin_test(&self, id: &str) -> Testing<'_> {
        lock(&self.testing).push(id.into());
        self.packs_changed.send_replace(());
        Testing {
            updates: self,
            pack: id.into(),
        }
    }

    /// Keeps how a test of the active pack ended that the user asked for. An unclear one says
    /// nothing and does not take the place of one that did.
    pub async fn keep_test(&self, id: &str, verdict: Verdict) -> Result<(), UpdatesError> {
        if verdict != Verdict::Unclear {
            self.database
                .set_pack_test(id, verdict.name(), unix_now())
                .await?;
            self.packs_changed.send_replace(());
        }
        Ok(())
    }

    async fn world(&self, asked: &Asked, run: Run) -> World {
        let list = self.signed_list();
        let settings = self.settings.current();
        let rows = or_default(self.database.packs().await);
        let active = self.active();
        let active_row = rows
            .iter()
            .find(|row| Some(&row.pack.id) == active.as_ref());

        let bundled_row = rows.iter().find(|row| row.pack.id == self.bundled.info.id);
        // The engine takes this one from the app itself, and repairs it.
        let mut installed = vec![installed(&self.bundled.info.id, bundled_row, true)];
        for row in &rows {
            let id = &row.pack.id;
            if *id == self.bundled.info.id || row.pack.origin == PackOrigin::Untested.name() {
                continue;
            }
            let is_intact = match list.as_ref().and_then(|list| list.manifest.pack(id)) {
                Some(entry) => self.packs.is_intact(entry).await,
                None => false,
            };
            installed.push(self::installed(id, Some(row), is_intact));
        }

        World {
            listed: list.as_deref().map(|list| self.listed(list)),
            bundled: Listed {
                id: self.bundled.info.id.clone(),
                state: EntryState::Current,
                released_at: self.bundled.released_at,
                fits: true,
                script: self.bundled.info.ani_cli_sha256.clone(),
            },
            installed,
            untested: active_row
                .filter(|row| row.pack.origin == PackOrigin::Untested.name())
                .filter(|_| !run.leaves_untested)
                .map(|row| Untested {
                    script: row.pack.ani_cli_sha256.clone(),
                    accepted_after: row.accepted_after,
                    is_revoked: list.as_ref().is_some_and(|list| {
                        list.manifest.is_revoked_script(&row.pack.ani_cli_sha256)
                    }),
                }),
            works: self.works(active_row).await,
            active,
            pin: settings.engine_pinned_pack.clone(),
            by_itself: self.installs_by_itself(),
            asked: asked.clone(),
            tested: run.tested,
            tried_install: run.tried_install,
            refused: run.refused,
        }
    }

    fn listed(&self, list: &SignedList) -> Vec<Listed> {
        let manifest = &list.manifest;
        let is_bundled = |id: &str| id == self.bundled.info.id;
        let mut listed: Vec<Listed> = manifest
            .packs
            .iter()
            .filter(|entry| {
                // Under the ID of the bundled pack only its own files make sense.
                let is_ours = entry.script.sha256 == self.bundled.info.ani_cli_sha256;
                entry.state != EntryState::Revoked && (!is_bundled(&entry.id) || is_ours)
            })
            .map(|entry| Listed {
                id: entry.id.clone(),
                state: entry.state,
                released_at: entry.released_at,
                // This build carries it, so it is for this build.
                fits: is_bundled(&entry.id) || entry.apps.fits(self.app),
                script: entry.script.sha256.clone(),
            })
            .collect();
        listed.extend(manifest.revoked_ids().map(|id| Listed {
            id: id.into(),
            state: EntryState::Revoked,
            released_at: 0,
            fits: true,
            script: String::new(),
        }));
        listed
    }

    async fn works(&self, active: Option<&StoredPack>) -> bool {
        let banner = self
            .engine
            .get()
            .is_some_and(|engine| *engine.banner().borrow());
        if banner {
            return false;
        }
        match active {
            Some(row) if row.test_result.as_deref() == Some(Verdict::Failed.name()) => {
                let tested_at = row.tested_at.unwrap_or_default();
                let worked = self.database.pack_worked_since(&row.pack.id, tested_at);
                or_default(worked.await)
            }
            _ => true,
        }
    }

    fn active(&self) -> Option<String> {
        self.engine.get().and_then(|engine| engine.active())
    }

    /// What the list says about a pack that this app may run. None for the bundled one, which
    /// is always there.
    fn entry(&self, id: &str) -> Result<Option<(Arc<SignedList>, PackEntry)>, UpdatesError> {
        let unknown = || UpdatesError::PackUnknown(id.into());
        let list = self.signed_list();
        if list
            .as_ref()
            .is_some_and(|list| list.manifest.is_revoked(id))
        {
            return Err(unknown());
        }
        if id == self.bundled.info.id {
            return Ok(None);
        }
        let list = list.ok_or_else(unknown)?;
        let entry = list.manifest.pack(id).cloned().ok_or_else(unknown)?;
        if entry.apps.fits(self.app) {
            return Ok(Some((list, entry)));
        }
        Err(match entry.apps.min.filter(|min| self.app < *min) {
            Some(min) => UpdatesError::PackNeedsNewerApp {
                pack: id.into(),
                version: min.to_string(),
            },
            None => unknown(),
        })
    }

    /// Makes sure a pack of the list is installed and whole.
    async fn put_in_place(&self, id: &str) -> Result<(), UpdatesError> {
        let Some((list, entry)) = self.entry(id)? else {
            return Ok(());
        };
        let rows = self.database.packs().await?;
        if rows.iter().any(|row| row.pack.id == id) && self.packs.is_intact(&entry).await {
            return Ok(());
        }
        let failed = |detail: String| UpdatesError::PackInstallFailed {
            pack: id.into(),
            detail,
        };
        let http = self
            .connection
            .client()
            .ok_or_else(|| failed("no usable connection".into()))?
            .also_allowing(&list.manifest.hosts())
            .map_err(|error| failed(error.to_string()))?;
        let info = self.packs.install(&http, &entry).await?;
        // The folder first: a row without one would claim a pack that is not there.
        self.database.add_pack(&row(&info)).await?;
        tracing::info!(pack = %id, "an engine pack was installed");
        Ok(())
    }

    /// The row first: without it the folder counts for nothing.
    async fn delete(&self, id: &str) -> Result<(), UpdatesError> {
        self.database.delete_pack(id).await?;
        if id.starts_with(UNTESTED) {
            // Its provider is its own, so nothing else can use them.
            or_default(self.database.delete_sources_at(id).await);
        }
        self.packs
            .remove(id)
            .await
            .map_err(|error| UpdatesError::PackInstallFailed {
                pack: id.into(),
                detail: error.to_string(),
            })
    }

    async fn forget_other_providers(&self, id: &str) {
        if let Some(pack) = or_default(self.database.pack(id).await) {
            or_default(self.database.delete_sources_of_others(&pack.provider).await);
        }
    }

    async fn set_pin(&self, id: Option<&str>) -> Result<(), StorageError> {
        self.settings
            .set(PIN, &id.map_or(Value::Null, |id| json!(id)))
            .await
    }

    fn offer(&self, id: &str) {
        let mut offered = lock(&self.offered);
        if offered.as_deref() != Some(id) {
            *offered = Some(id.into());
            self.tell(Change::Available(self.offer_of(id)));
        }
    }

    fn offer_of(&self, id: &str) -> PackOffer {
        PackOffer {
            pack: id.into(),
            version: self.ani_cli_version(id),
        }
    }

    fn ani_cli_version(&self, id: &str) -> String {
        if id == self.bundled.info.id {
            return self.bundled.info.ani_cli_version.clone();
        }
        self.signed_list()
            .and_then(|list| Some(list.manifest.pack(id)?.ani_cli_version.clone()))
            // A withdrawn pack may be listed by its ID alone, which begins with the version. The
            // rest of it is nothing for the user.
            .unwrap_or_else(|| id.split('-').next().unwrap_or(id).into())
    }

    async fn toast(&self, code: &str, level: ToastLevel, pack: &str) {
        // The list does not know an untested pack.
        let version = match or_default(self.database.pack(pack).await) {
            Some(row) => row.ani_cli_version,
            None => self.ani_cli_version(pack),
        };
        self.tell(Change::Toast(Toast {
            code: code.into(),
            params: [("version".to_owned(), ErrorParam::Text(version))].into(),
            level,
        }));
    }

    fn tell(&self, change: Change) {
        // Nobody listens any more when the app ends.
        let _ = self.changes.send(change);
    }
}

/// What has happened since [`Updates::settle`] began.
#[derive(Debug, Clone, Default)]
struct Run {
    /// The untested pack in use does not count any more.
    leaves_untested: bool,
    tested: bool,
    tried_install: bool,
    refused: std::collections::HashSet<String>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_removable(world: &World, id: &str) -> bool {
    id != world.bundled.id
        && (world.active.as_deref() != Some(id) || world.untested.is_some())
        && world.pin.as_deref() != Some(id)
        && world.candidate().is_none_or(|entry| entry.id != id)
}

fn installed(id: &str, row: Option<&StoredPack>, intact: bool) -> Installed {
    let recent = i64::try_from(RECENT.as_secs()).unwrap_or(i64::MAX);
    let now = unix_now();
    let test = row.and_then(|row| row.test_result.as_deref());
    let tested_at = row.and_then(|row| row.tested_at);
    Installed {
        id: id.into(),
        intact,
        test: test.and_then(Verdict::named),
        // A time to come is one of a clock that was set back.
        test_is_due: tested_at.is_none_or(|at| !(0..recent).contains(&(now - at))),
        activated_at: row.and_then(|row| row.activated_at),
    }
}

fn row(info: &PackInfo) -> PackRow {
    PackRow {
        id: info.id.clone(),
        ani_cli_version: info.ani_cli_version.clone(),
        ani_cli_sha256: info.ani_cli_sha256.clone(),
        provider: info.provider.clone(),
        bridge_protocol: info.bridge_protocol,
        bridge_sha256: info.bridge_sha256.clone(),
        origin: info.origin.name().into(),
        fallback_only: info.bridge_sha256.is_none(),
        mode_scope: info
            .bridge_sha256
            .as_ref()
            .map(|_| info.mode_scope.name().into()),
        installed_at: unix_now(),
    }
}

/// For what nobody waits for.
fn quietly(result: Result<(), UpdatesError>) {
    match result {
        Ok(()) => {}
        Err(error @ UpdatesError::ManifestUnreachable(_)) => {
            tracing::info!(%error, "no check for engine updates");
        }
        Err(error) => tracing::warn!(%error, "engine updates"),
    }
}

/// Without the database the packs that are known now go on working.
fn or_default<T: Default>(result: Result<T, StorageError>) -> T {
    result.unwrap_or_else(|error| {
        tracing::warn!(%error, "engine updates could not use the database");
        T::default()
    })
}
