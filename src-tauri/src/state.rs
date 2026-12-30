// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use moonreel_catalog::Catalog;
use moonreel_common::error::CommandError;
use moonreel_common::ids::AnilistId;
use moonreel_common::install_kind::InstallKind;
use moonreel_common::paths::{AppPaths, player_sockets_in};
use moonreel_player::Player;
use moonreel_storage::settings::{Settings, SettingsDefaults, SettingsStore};
use moonreel_storage::{Database, StorageError};
use moonreel_tools::discovery::{Discovery, Tool};
use moonreel_tools::process::Processes;
use moonreel_tools::setup::{Setup, SetupParts};
use moonreel_trackers::TrackerError;
use moonreel_trackers::service::TrackerService;
use tokio::sync::watch;
use tokio::time::timeout;

use crate::background::Background;
use crate::catalog::Listings;
use crate::identity::{Changes, Identity};
use crate::local_runtime::{LocalRuntime, ScanGuard};
use crate::logging::Logging;
use crate::overrides::Overrides;
use crate::player;
use crate::trackers::{self, Trackers};
use crate::updater::Updater;

/// A database or a player that hangs must not keep the app, and the programs it started, alive.
const LONGEST_STEP_OF_THE_END: Duration = Duration::from_secs(10);

/// Folders the host gives to the services at startup.
#[derive(Clone)]
pub struct Places {
    pub home: PathBuf,
    pub runtime: Option<PathBuf>,
    pub paths: AppPaths,
    #[cfg(test)]
    pub search_path: Option<std::ffi::OsString>,
}

/// Everything the commands work on. Made once at start and never replaced.
pub struct AppState {
    version: String,
    storage: Storage,
    logging: Logging,
    /// Every program that Moonreel started.
    processes: Processes,
    /// Or why they do not run.
    services: Result<Services, CommandError>,
    /// None without a database, and before `start_catalog`.
    listings: Option<Listings>,
    /// None without a database, and before `start_trackers`.
    trackers: Option<Trackers>,
    /// None without a database, and before `start_updater`.
    updater: Option<Updater>,
    background: Mutex<Background>,
    /// Whether the notice of the first run has been accepted.
    accepted: watch::Sender<bool>,
    replacing: AtomicBool,
    end: End,
    video_surface: Arc<crate::video_surface::GtkVideoSurface>,
    local: LocalRuntime,
}

/// What needs the database.
struct Services {
    discovery: Arc<Discovery>,
    setup: Arc<Setup>,
    player: Arc<Player>,
    identity: Arc<Identity>,
}

/// What the services tell the page, besides what can be watched.
pub struct Told {
    pub player: player::Events,
    pub changes: Changes,
}

enum Storage {
    Open {
        database: Database,
        settings: Arc<SettingsStore>,
    },
    /// The app still opens its window, to say what is wrong.
    Failed {
        error: CommandError,
        defaults: Arc<Settings>,
        /// The database that could not be opened.
        file: PathBuf,
    },
}

impl AppState {
    pub async fn open(
        database: &Path,
        defaults: SettingsDefaults,
        version: String,
        logging: Logging,
    ) -> Self {
        let storage = match Storage::open(database, defaults.clone()).await {
            Ok(storage) => storage,
            Err(error) => {
                tracing::error!(%error, "the database could not be opened");
                Storage::Failed {
                    error: error.into(),
                    defaults: Arc::new(Settings::defaults(&defaults)),
                    file: database.to_owned(),
                }
            }
        };
        let accepted = match &storage {
            Storage::Open { settings, .. } => settings.internal().notice_accepted_at.is_some(),
            Storage::Failed { .. } => false,
        };
        let state = Self {
            version,
            storage,
            logging,
            processes: Processes::default(),
            services: Err(CommandError::internal("services have not started")),
            listings: None,
            trackers: None,
            updater: None,
            background: Mutex::default(),
            accepted: watch::Sender::new(accepted),
            replacing: AtomicBool::new(false),
            end: End::default(),
            video_surface: Arc::new(crate::video_surface::GtkVideoSurface::new()),
            local: LocalRuntime::new(),
        };
        state.apply_settings().await;
        state
    }

    /// Bounds concurrent local episode thumbnail extractions.
    pub fn thumb_limit(&self) -> Arc<tokio::sync::Semaphore> {
        self.local.thumb_limit()
    }

    /// Attempts to claim the single active library scan slot, returning an RAII guard that
    /// releases it automatically on drop (including panic or future cancellation).
    pub fn try_begin_scan(&self) -> Option<ScanGuard<'_>> {
        self.local.try_begin_scan()
    }

    /// Signals the background folder watcher to reload enabled roots.
    pub fn notify_roots_changed(&self) {
        self.local.notify_roots_changed();
    }

    /// Subscribes to library root configuration changes.
    pub fn roots_changes(&self) -> watch::Receiver<u64> {
        self.local.roots_changes()
    }

    /// The catalog needs the database and the settings.
    pub fn start_catalog(&mut self, images: PathBuf, overrides: &Overrides) {
        if let Storage::Open { database, settings } = &self.storage {
            self.listings = Some(Listings::start(
                database.clone(),
                settings.clone(),
                images,
                &self.version,
                overrides,
            ));
        }
    }

    /// The trackers need the catalog. `tokens` is the file for the tokens on a system without a
    /// keychain.
    pub fn start_trackers(&mut self, tokens: PathBuf) -> Option<trackers::Events> {
        let (Storage::Open { database, settings }, Some(listings)) =
            (&self.storage, &self.listings)
        else {
            return None;
        };
        let (trackers, events) = Trackers::start(
            database.clone(),
            settings.clone(),
            listings,
            &self.version,
            tokens,
        );
        self.trackers = Some(trackers);
        Some(events)
    }

    /// The updates of the app itself need the database and the settings.
    pub fn start_updater(&mut self, overrides: &Overrides) {
        if let Storage::Open { settings, .. } = &self.storage {
            self.updater = Some(Updater::new(settings.clone(), &self.version, overrides));
        }
    }

    /// Starts tool discovery, setup, identity, and the local player.
    pub async fn start_services(&mut self, places: Places) -> Option<Told> {
        let (services, told) = match self.services(places).await {
            Ok((services, told)) => (Ok(services), Some(told)),
            Err(error) => (Err(error), None),
        };
        self.services = services;
        told
    }

    async fn services(&self, places: Places) -> Result<(Services, Told), CommandError> {
        let (database, settings) = match &self.storage {
            Storage::Open { database, settings } => (database.clone(), settings.clone()),
            Storage::Failed { error, .. } => return Err(error.clone()),
        };
        let for_player = player::Places {
            home: places.home.clone(),
            sockets: match &places.runtime {
                Some(folder) => player_sockets_in(folder),
                None => places.paths.sockets(),
            },
        };
        let catalog = match &self.listings {
            Some(listings) => listings.catalog.clone(),
            None => return Err(CommandError::internal("the catalog has not started")),
        };
        let (identity, changes) = Identity::new(catalog);
        let processes = self.processes.clone();
        let search_path = {
            #[cfg(test)]
            {
                places
                    .search_path
                    .unwrap_or_else(|| std::env::var_os("PATH").unwrap_or_default())
            }
            #[cfg(not(test))]
            {
                std::env::var_os("PATH").unwrap_or_default()
            }
        };
        let discovery = Arc::new(Discovery::new(
            processes.clone(),
            search_path,
            std::env::vars_os().collect(),
            places.paths.scratch(),
            user_paths(&settings.current()),
        ));
        let for_setup = settings.clone();
        let setup = Setup::open(SetupParts {
            discovery: discovery.clone(),
            kind: InstallKind::of_this_program(),
            wants_flatpak: Box::new(move || for_setup.current().mpv_flatpak),
        });
        let modules = player::Modules {
            discovery: discovery.clone(),
            processes,
            database,
            settings,
            extras: identity.clone(),
            video_surface: self.video_surface.clone(),
        };
        let (player, events) = player::start(modules, for_player);
        let player = Arc::new(player);
        identity.join(&player);
        let services = Services {
            discovery,
            setup,
            player,
            identity,
        };
        let told = Told {
            player: events,
            changes,
        };
        Ok((services, told))
    }

    /// What a closed window does. Not to be held across a call to anything else.
    pub fn background(&self) -> MutexGuard<'_, Background> {
        // A panic while it was held leaves nothing half done that would matter.
        self.background
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Resolves once the notice is accepted. Moonreel itself contacts nobody before that
    /// (docs/02, First-run setup), also for someone who used it before there was a setup.
    pub fn notice_accepted(&self) -> impl Future<Output = ()> + Send + use<> {
        let mut accepted = self.accepted.subscribe();
        async move {
            // The state goes with the app, and then nothing is left to ask for.
            if accepted.wait_for(|accepted| *accepted).await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    }

    /// Whether the first-run notice has already been accepted.
    pub fn is_notice_accepted(&self) -> bool {
        *self.accepted.borrow()
    }

    /// The acceptance has been stored.
    pub fn set_notice_accepted(&self) {
        self.accepted.send_replace(true);
    }

    fn running(&self) -> Result<&Services, CommandError> {
        self.services.as_ref().map_err(Clone::clone)
    }

    pub fn trackers(&self) -> Result<&Trackers, CommandError> {
        match &self.trackers {
            Some(trackers) => Ok(trackers),
            None => Err(self
                .storage_error()
                .unwrap_or_else(|| CommandError::internal("the trackers have not started"))),
        }
    }

    /// Has a change of the library go to the trackers too. The change stands without it: the
    /// next sync finds what was not queued.
    pub async fn tell_trackers(
        &self,
        tell: impl AsyncFnOnce(&TrackerService) -> Result<(), TrackerError>,
    ) {
        if let Some(trackers) = &self.trackers
            && let Err(error) = tell(&trackers.service).await
        {
            tracing::warn!(%error, "a change was not queued for the trackers");
        }
    }

    /// The updates of the app itself.
    pub fn updater(&self) -> Result<&Updater, CommandError> {
        match &self.updater {
            Some(updater) => Ok(updater),
            None => Err(self
                .storage_error()
                .unwrap_or_else(|| CommandError::internal("the updater has not started"))),
        }
    }

    pub fn discovery(&self) -> Result<&Discovery, CommandError> {
        Ok(&self.running()?.discovery)
    }

    pub fn setup(&self) -> Result<&Arc<Setup>, CommandError> {
        Ok(&self.running()?.setup)
    }

    pub fn player(&self) -> Result<&Player, CommandError> {
        Ok(&self.running()?.player)
    }

    /// The catalog, for a task that goes on by itself.
    pub fn shared_catalog(&self) -> Option<Arc<Catalog>> {
        let listings = self.listings.as_ref()?;
        Some(listings.catalog.clone())
    }

    /// What was watched of `show`, or of every show, has been forgotten. A session that plays
    /// has to hear it, or it takes its mark for stored.
    pub fn marks_cleared(&self, show: Option<AnilistId>) {
        if let Ok(player) = self.player() {
            player.marks_cleared(show);
        }
    }

    /// Tells the parts of the app when a show gets another ID.
    pub fn identity(&self) -> Result<&Identity, CommandError> {
        Ok(&self.running()?.identity)
    }

    pub fn catalog(&self) -> Result<&Catalog, CommandError> {
        match &self.listings {
            Some(listings) => Ok(&listings.catalog),
            None => Err(self
                .storage_error()
                .unwrap_or_else(|| CommandError::internal("the catalog has not started"))),
        }
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn video_surface(&self) -> &Arc<crate::video_surface::GtkVideoSurface> {
        &self.video_surface
    }

    /// Why the data cannot be used, or cannot be changed.
    pub fn storage_error(&self) -> Option<CommandError> {
        match &self.storage {
            Storage::Open { database, .. } => database.write_error().map(Into::into),
            Storage::Failed { error, .. } => Some(error.clone()),
        }
    }

    /// The settings in force: the defaults when the database could not be opened.
    pub fn settings(&self) -> Arc<Settings> {
        match &self.storage {
            Storage::Open { settings, .. } => settings.current(),
            Storage::Failed { defaults, .. } => defaults.clone(),
        }
    }

    /// The database file, when it is damaged: the one case in which it may be replaced.
    pub fn damaged_database(&self) -> Option<&Path> {
        match &self.storage {
            Storage::Failed { error, file, .. } if error.code == "storage.corrupt" => Some(file),
            _ => None,
        }
    }

    /// For what removes or replaces the data as a whole, which ends the app: false when that
    /// is under way already.
    pub fn claim_data(&self) -> bool {
        !self.replacing.swap(true, Ordering::SeqCst)
    }

    /// It did not happen after all.
    pub fn release_data(&self) {
        self.replacing.store(false, Ordering::SeqCst);
    }

    pub fn end(&self) -> &End {
        &self.end
    }

    pub fn database(&self) -> Result<&Database, CommandError> {
        match &self.storage {
            Storage::Open { database, .. } => Ok(database),
            Storage::Failed { error, .. } => Err(error.clone()),
        }
    }

    pub fn settings_store(&self) -> Result<&SettingsStore, CommandError> {
        match &self.storage {
            Storage::Open { settings, .. } => Ok(settings),
            Storage::Failed { error, .. } => Err(error.clone()),
        }
    }

    /// What the page has named under `key`, in the user's language. Empty until it has.
    pub fn host_string(&self, key: &str) -> String {
        let store = self.settings_store().ok();
        store
            .and_then(|store| store.internal().host_strings.get(key).cloned())
            .unwrap_or_default()
    }

    /// Hands changed settings to the parts of the host that keep a copy.
    pub async fn apply_settings(&self) {
        let settings = self.settings();
        self.logging.set_level(settings.log_level);
        self.local.set_watches(settings.library_watch_folders);
        self.video_surface
            .set_light_theme(settings.theme == moonreel_storage::settings::Theme::Light);
        if let Some(listings) = &self.listings {
            listings.set_proxy(&self.version, &settings.proxy);
            if let Some(trackers) = &self.trackers {
                trackers.set_proxy(listings, &self.version, &settings.proxy);
            }
        }
        if let Some(updater) = &self.updater {
            updater.set_proxy(&self.version, &settings.proxy);
            updater.service.settings_changed();
        }
        if let Ok(services) = self.running() {
            let paths = user_paths(&settings);
            services.discovery.set_user_paths(paths).await;
        }
    }

    /// The shutdown order of docs/03-architecture.md.
    pub async fn close(&self) {
        self.end.begin();
        if let Some(updater) = &self.updater {
            in_time("the new version", updater.service.close()).await;
        }
        if let Ok(services) = self.running() {
            in_time("the player", services.player.close()).await;
        }
        if let Storage::Open { database, .. } = &self.storage {
            in_time("the database", database.close()).await;
        }
        in_time("the programs", self.processes.shutdown()).await;
        tracing::info!("Moonreel stopped");
        self.logging.stop();
    }
}

pub fn user_paths(settings: &Settings) -> HashMap<Tool, PathBuf> {
    let mut paths = HashMap::new();
    let pairs = [
        (Tool::Mpv, &settings.mpv_path),
        (Tool::Vlc, &settings.vlc_path),
        (Tool::Syncplay, &settings.syncplay_path),
    ];
    for (tool, value) in pairs {
        if !value.is_empty() {
            paths.insert(tool, PathBuf::from(value));
        }
    }
    paths
}

/// Whether the app is ending, and whether it starts again then.
#[derive(Debug, Default)]
pub struct End(Mutex<Ending>);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Ending {
    #[default]
    No,
    ForGood,
    ToStartAgain,
}

impl End {
    /// Also when it was about to start again.
    pub fn quit(&self) {
        *self.lock() = Ending::ForGood;
    }

    /// False when it is ending already.
    pub fn restart(&self) -> bool {
        self.go_from_no_to(Ending::ToStartAgain)
    }

    /// The end has come, whoever wanted it. Too late for a restart from here on.
    pub fn begin(&self) {
        self.go_from_no_to(Ending::ForGood);
    }

    pub fn starts_again(&self) -> bool {
        *self.lock() == Ending::ToStartAgain
    }

    pub fn is_ending(&self) -> bool {
        *self.lock() != Ending::No
    }

    fn go_from_no_to(&self, ending: Ending) -> bool {
        let mut now = self.lock();
        let goes = *now == Ending::No;
        if goes {
            *now = ending;
        }
        goes
    }

    fn lock(&self) -> MutexGuard<'_, Ending> {
        // A panic while it was held leaves nothing half done.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

async fn in_time(what: &str, step: impl Future<Output = ()>) {
    if timeout(LONGEST_STEP_OF_THE_END, step).await.is_err() {
        tracing::warn!("{what} did not end in time");
    }
}

impl Storage {
    async fn open(file: &Path, defaults: SettingsDefaults) -> Result<Self, StorageError> {
        let database = Database::open(file).await?;
        if let Some(error) = database.write_error() {
            tracing::warn!(%error, "the database is open for reading only");
        }
        let settings = match SettingsStore::load(database.clone(), defaults).await {
            Ok(settings) => Arc::new(settings),
            Err(error) => {
                database.close().await;
                return Err(error);
            }
        };
        Ok(Self::Open { database, settings })
    }
}

#[cfg(test)]
#[path = "state_test.rs"]
pub(crate) mod state_test;
