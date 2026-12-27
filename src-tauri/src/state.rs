// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use moonreel_catalog::Catalog;
use moonreel_common::error::CommandError;
use moonreel_common::ids::AnilistId;
use moonreel_common::install_kind::InstallKind;
use moonreel_common::paths::player_sockets_in;
use moonreel_downloads::{Downloads, Files, free_space};
use moonreel_engine::service::EngineService;
use moonreel_engine::{Engine, EngineError, EngineStatus};
use moonreel_player::Player;
use moonreel_player::media_controls::SystemMedia;
use moonreel_storage::settings::{Settings, SettingsDefaults, SettingsStore};
use moonreel_storage::{AnicliHistory, Database, StorageError};
use moonreel_tools::discovery::Discovery;
use moonreel_tools::managed::Store;
use moonreel_tools::process::Processes;
use moonreel_tools::setup::{Setup, SetupParts, SetupProgresses};
use moonreel_updates::{Message, Updates};
use tokio::sync::watch;
use tokio::time::timeout;

use crate::background::Background;
use crate::catalog::Listings;
use crate::downloads;
use crate::engine::{self, Packs, Places};
use crate::identity::{Changes, Identity};
use crate::logging::Logging;
use crate::overrides::Overrides;
use crate::player;
use crate::setup;
use crate::tray::Tray;
use crate::updater::Updater;
use crate::updates::PackUpdates;

/// A database or a player that hangs must not keep the app, and the programs it started, alive.
const LONGEST_STEP_OF_THE_END: Duration = Duration::from_secs(10);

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
    /// None without a database, and before `start_updater`.
    updater: Option<Updater>,
    /// None without a database, and before `start_history`.
    history: Option<Arc<AnicliHistory>>,
    background: Mutex<Background>,
    pub tray: Tray,
    /// Whether the computer is to be held awake.
    awake: watch::Sender<bool>,
    /// Whether the page listens to events. One sent before is lost.
    page_listens: watch::Sender<bool>,
    /// Whether the notice of the first run has been accepted.
    accepted: watch::Sender<bool>,
    replacing: AtomicBool,
    end: End,
}

/// What needs the database.
struct Services {
    engine: Arc<EngineService>,
    updates: PackUpdates,
    discovery: Arc<Discovery>,
    setup: Arc<Setup>,
    player: Arc<Player>,
    downloads: Arc<Downloads>,
    files: Arc<Files>,
    identity: Arc<Identity>,
}

/// What the services tell the page, besides what can be watched.
pub struct Told {
    pub player: player::Events,
    pub changes: Changes,
    pub downloads: downloads::Events,
    pub updates: moonreel_updates::Changes,
    pub setup: SetupProgresses,
    /// The player has it. The start gives it the window.
    pub media: Arc<SystemMedia>,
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
            services: Err(EngineError::NoPack.into()),
            listings: None,
            updater: None,
            history: None,
            background: Mutex::default(),
            tray: Tray::default(),
            awake: watch::Sender::new(false),
            page_listens: watch::Sender::new(false),
            accepted: watch::Sender::new(accepted),
            replacing: AtomicBool::new(false),
            end: End::default(),
        };
        state.apply_settings().await;
        state
    }

    /// The catalog needs the database and the settings, not the engine.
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

    /// The updates of the app itself need the database and the settings, and nothing else: a
    /// newer version may be what mends the rest.
    pub fn start_updater(&mut self, overrides: &Overrides) {
        if let Storage::Open { settings, .. } = &self.storage {
            self.updater = Some(Updater::new(settings.clone(), &self.version, overrides));
        }
    }

    /// ani-cli's history file, which the library reads and may write. It needs the database
    /// and the settings, not the engine.
    pub fn start_history(&mut self, file: PathBuf) {
        if let Storage::Open { database, settings } = &self.storage {
            let history = AnicliHistory::new(file, database.clone(), settings.clone());
            self.history = Some(Arc::new(history));
        }
    }

    /// The place of the engine and the player in the start-up order: after the settings,
    /// before the window, and after the catalog, which knows the shows. Gives what they tell, if
    /// they run.
    pub async fn start_services(&mut self, places: Places, overrides: &Overrides) -> Option<Told> {
        let (services, told) = match self.services(places, overrides).await {
            Ok((services, told)) => (Ok(services), Some(told)),
            Err(error) => (Err(error), None),
        };
        self.services = services;
        told
    }

    async fn services(
        &self,
        places: Places,
        overrides: &Overrides,
    ) -> Result<(Services, Told), CommandError> {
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
        let for_downloads = downloads::Places {
            home: places.home.clone(),
            scratch: places.paths.scratch(),
        };
        let catalog = match &self.listings {
            Some(listings) => listings.catalog.clone(),
            None => return Err(CommandError::internal("the catalog has not started")),
        };
        let history = match &self.history {
            Some(history) => history.clone(),
            None => return Err(CommandError::internal("the history has not started")),
        };
        let (identity, changes) = Identity::new(catalog);
        let processes = self.processes.clone();
        let brought = engine::pack_of_this_run(places.resources.clone(), overrides).await?;
        let (bundled, resources) = brought;
        let (updates, updates_told) = PackUpdates::open(
            database.clone(),
            settings.clone(),
            &places.paths,
            &bundled,
            &self.version,
            overrides,
        )
        .await?;
        let tools = Store::new(places.paths.tools());
        let packs = Packs {
            bundled,
            resources,
            listed: updates.service.for_engine(),
        };
        let (engine, discovery) = engine::start(
            database.clone(),
            places,
            packs,
            &settings.current(),
            processes.clone(),
            identity.clone(),
            overrides,
        )
        .await?;
        updates.join(engine.clone());
        let for_setup = settings.clone();
        let (setup, setup_told) = Setup::open(SetupParts {
            updates: updates.service.clone(),
            discovery: discovery.clone(),
            store: tools,
            kind: InstallKind::of_this_program(),
            wants_flatpak: Box::new(move || for_setup.current().mpv_flatpak),
            free_space,
        })
        .await;
        setup::tell_the_engine(&setup, engine.clone());
        let modules = downloads::Modules {
            engine: engine.clone(),
            discovery: discovery.clone(),
            processes: processes.clone(),
            database: database.clone(),
            settings: settings.clone(),
            names: identity.clone(),
        };
        let (downloads, files, downloads_told) = downloads::start(modules, for_downloads);
        let downloads = Arc::new(downloads);
        let modules = player::Modules {
            engine: engine.clone(),
            discovery: discovery.clone(),
            processes,
            database,
            settings,
            history,
            extras: identity.clone(),
        };
        let (player, events, media) = player::start(modules, for_player);
        let player = Arc::new(player);
        identity.join(&engine, &player, &downloads);
        let services = Services {
            engine,
            updates,
            discovery,
            setup,
            player,
            downloads,
            files: Arc::new(files),
            identity,
        };
        let told = Told {
            player: events,
            changes,
            downloads: downloads_told,
            updates: updates_told,
            setup: setup_told,
            media,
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

    /// The acceptance has been stored.
    pub fn set_notice_accepted(&self) {
        self.accepted.send_replace(true);
    }

    /// How many wait for the notice to be accepted.
    #[cfg(all(test, feature = "e2e"))]
    pub fn waiting_for_the_notice(&self) -> usize {
        self.accepted.receiver_count()
    }

    pub fn set_page_listens(&self, listens: bool) {
        self.page_listens.send_replace(listens);
    }

    pub fn page_listens(&self) -> watch::Receiver<bool> {
        self.page_listens.subscribe()
    }

    #[cfg(target_os = "linux")]
    pub fn awake(&self) -> watch::Receiver<bool> {
        self.awake.subscribe()
    }

    /// After a change to the downloads or to the settings.
    pub fn update_awake(&self) {
        let wanted = self.settings().downloads_prevent_sleep && self.background().keeps_awake();
        self.awake
            .send_if_modified(|held| std::mem::replace(held, wanted) != wanted);
    }

    fn running(&self) -> Result<&Services, CommandError> {
        self.services.as_ref().map_err(Clone::clone)
    }

    pub fn engine(&self) -> Result<&EngineService, CommandError> {
        Ok(&self.running()?.engine)
    }

    pub fn updates(&self) -> Result<&Arc<Updates>, CommandError> {
        Ok(&self.running()?.updates.service)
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

    /// The messages of the project. None without an engine.
    pub fn messages(&self) -> Vec<Message> {
        self.updates()
            .map(|updates| updates.messages())
            .unwrap_or_default()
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

    pub fn downloads(&self) -> Result<&Downloads, CommandError> {
        Ok(&self.running()?.downloads)
    }

    /// The catalog, for a task that goes on by itself.
    pub fn shared_catalog(&self) -> Option<Arc<Catalog>> {
        let listings = self.listings.as_ref()?;
        Some(listings.catalog.clone())
    }

    /// The downloaded files.
    pub fn files(&self) -> Result<&Arc<Files>, CommandError> {
        Ok(&self.running()?.files)
    }

    /// What was watched of `show`, or of every show, has been forgotten. A session that plays
    /// has to hear it, or it takes its mark for stored.
    pub fn marks_cleared(&self, show: Option<AnilistId>) {
        // Without services nothing plays.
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

    pub fn anicli_history(&self) -> Result<&AnicliHistory, CommandError> {
        match &self.history {
            Some(history) => Ok(history),
            None => Err(self
                .storage_error()
                .unwrap_or_else(|| CommandError::internal("the history has not started"))),
        }
    }

    /// Without an engine it says no more than why.
    pub fn engine_status(&self) -> EngineStatus {
        match self.engine() {
            Ok(engine) => engine.status(),
            Err(problem) => EngineStatus {
                problem: Some(problem),
                ..EngineStatus::default()
            },
        }
    }

    pub fn version(&self) -> &str {
        &self.version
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

    /// Hands changed settings to the parts of the host that keep a copy.
    pub async fn apply_settings(&self) {
        let settings = self.settings();
        self.logging.set_level(settings.log_level);
        if let Some(listings) = &self.listings {
            listings.set_proxy(&self.version, &settings.proxy);
        }
        if let Some(updater) = &self.updater {
            updater.set_proxy(&self.version, &settings.proxy);
            updater.service.settings_changed();
        }
        if let Ok(services) = self.running() {
            services.engine.set_proxy(settings.proxy.clone());
            let paths = engine::user_paths(&settings);
            services.discovery.set_user_paths(paths).await;
            engine::set_impersonation(&services.discovery, &settings).await;
            services.engine.tools_changed().await;
            services.downloads.settings_changed();
            services.updates.set_proxy(&self.version, &settings.proxy);
            services.updates.service.settings_changed();
        }
        self.update_awake();
    }

    /// The shutdown order of docs/03-architecture.md.
    pub async fn close(&self) {
        self.end.begin();
        if let Some(updater) = &self.updater {
            in_time("the new version", updater.service.close()).await;
        }
        if let Ok(services) = self.running() {
            tokio::join!(
                in_time("the player", services.player.close()),
                in_time("the downloads", services.downloads.close()),
                in_time("the installations", services.setup.close()),
            );
        }
        if let Storage::Open { database, .. } = &self.storage {
            in_time("the database", database.close()).await;
        }
        in_time("the programs", self.processes.shutdown()).await;
        tracing::info!("Moonreel stopped");
        self.logging.stop();
    }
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
mod state_test;
