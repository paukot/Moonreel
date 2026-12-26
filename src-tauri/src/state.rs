// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;
use std::sync::Arc;

use moonreel_common::error::CommandError;
use moonreel_engine::service::EngineService;
use moonreel_engine::{Engine, EngineError, EngineStatus};
use moonreel_storage::settings::{Settings, SettingsDefaults, SettingsStore};
use moonreel_storage::{Database, StorageError};

use crate::engine::{self, Places};
use crate::logging::Logging;
use crate::overrides::Overrides;

/// Everything the commands work on. Made once at start and never replaced.
pub struct AppState {
    version: String,
    storage: Storage,
    logging: Logging,
    /// Or why there is none.
    engine: Result<Arc<EngineService>, CommandError>,
}

enum Storage {
    Open {
        database: Database,
        settings: SettingsStore,
    },
    /// The app still opens its window, to say what is wrong.
    Failed {
        error: CommandError,
        defaults: Arc<Settings>,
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
                }
            }
        };
        let state = Self {
            version,
            storage,
            logging,
            engine: Err(EngineError::NoPack.into()),
        };
        state.apply_settings();
        state
    }

    /// The engine's place in the start-up order: after the settings, before the window.
    pub async fn start_engine(&mut self, places: Places, overrides: &Overrides) {
        let database = match &self.storage {
            Storage::Open { database, .. } => database.clone(),
            Storage::Failed { error, .. } => {
                self.engine = Err(error.clone());
                return;
            }
        };
        let proxy = self.settings().proxy.clone();
        let started = engine::start(database, places, proxy, overrides).await;
        self.engine = started.map_err(Into::into);
    }

    pub fn engine(&self) -> Result<&EngineService, CommandError> {
        self.engine.as_deref().map_err(Clone::clone)
    }

    /// Empty without an engine.
    pub fn engine_status(&self) -> EngineStatus {
        self.engine()
            .map(|engine| engine.status())
            .unwrap_or_default()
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

    pub fn settings_store(&self) -> Result<&SettingsStore, CommandError> {
        match &self.storage {
            Storage::Open { settings, .. } => Ok(settings),
            Storage::Failed { error, .. } => Err(error.clone()),
        }
    }

    /// Hands changed settings to the parts of the host that keep a copy.
    pub fn apply_settings(&self) {
        let settings = self.settings();
        self.logging.set_level(settings.log_level);
        if let Ok(engine) = self.engine() {
            engine.set_proxy(settings.proxy.clone());
        }
    }

    /// The end of the shutdown order in docs/03-architecture.md.
    pub async fn close(&self) {
        if let Storage::Open { database, .. } = &self.storage {
            database.close().await;
        }
        tracing::info!("Moonreel stopped");
        self.logging.stop();
    }
}

impl Storage {
    async fn open(file: &Path, defaults: SettingsDefaults) -> Result<Self, StorageError> {
        let database = Database::open(file).await?;
        if let Some(error) = database.write_error() {
            tracing::warn!(%error, "the database is open for reading only");
        }
        let settings = SettingsStore::load(database.clone(), defaults).await?;
        Ok(Self::Open { database, settings })
    }
}

#[cfg(test)]
#[path = "state_test.rs"]
mod state_test;
