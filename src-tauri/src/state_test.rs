// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};

use moonreel_common::paths::AppPaths;
use moonreel_storage::settings::{SettingsDefaults, Theme};
use moonreel_storage::{restore_backup, start_fresh};
use serde_json::json;
use tauri::async_runtime::block_on;
use tempfile::TempDir;

use crate::commands::app::bootstrap;
use crate::logging::Logging;
use crate::overrides::Overrides;
use crate::reset::replace_damaged;
use crate::state::{AppState, End, Places};

pub struct Host {
    root: TempDir,
}

impl Host {
    pub fn new() -> Self {
        Self {
            root: TempDir::new().unwrap(),
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    pub fn start_with_services(&self) -> AppState {
        self.start(&Overrides::default())
    }

    #[cfg(feature = "e2e")]
    pub fn overrides(&self, _bundled: Option<PathBuf>) -> Overrides {
        Overrides {
            data: Some(self.path("data")),
            ..Overrides::default()
        }
    }

    pub fn start(&self, overrides: &Overrides) -> AppState {
        let paths = AppPaths::new(
            self.path("data"),
            self.path("cache"),
            self.path("logs"),
            self.path("videos"),
        )
        .for_testing();
        paths.create().unwrap();
        let defaults = SettingsDefaults {
            downloads_folder: paths.default_downloads().to_string_lossy().into_owned(),
            pre_release: true,
        };
        let logging = Logging::start(paths.logs(), None);
        let mut state = block_on(AppState::open(
            &paths.database(),
            defaults,
            "1.2.3".into(),
            logging,
        ));
        state.start_catalog(paths.images(), overrides);
        if let Ok(catalog) = state.catalog() {
            catalog.set_http(None);
        }
        state.start_updater(overrides);
        state.start_history(self.path("ani-hsts"));
        let places = Places {
            home: self.path("home"),
            runtime: None,
            paths,
            search_path: Some(self.path("bin").into_os_string()),
        };
        block_on(state.start_services(places));
        state
    }
}

fn open(folder: &Path) -> AppState {
    let defaults = SettingsDefaults {
        downloads_folder: "/videos/Moonreel".into(),
        pre_release: true,
    };
    let logging = Logging::start(folder, None);
    let database = folder.join("moonreel.db");
    block_on(AppState::open(&database, defaults, "1.2.3".into(), logging))
}

/// Whoever quits while a new version takes the old one's place does not want it to come back.
#[test]
fn the_app_starts_again_only_when_nobody_wants_it_gone() {
    let end = End::default();
    assert!(!end.starts_again());
    assert!(end.restart());
    assert!(end.starts_again());
    end.quit();
    assert!(!end.starts_again(), "a quit counts more");

    // The app's own end, such as that of the player behind a closed window, is not a quit.
    let end = End::default();
    assert!(end.restart());
    end.begin();
    assert!(end.starts_again());

    let end = End::default();
    end.quit();
    assert!(!end.restart());
    assert!(!end.starts_again());

    // The end can also come from elsewhere, and is too late for a restart.
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    block_on(state.close());
    assert!(!state.end().restart());
    let state = open(folder.path());
    assert!(state.end().restart());
    block_on(state.close());
    assert!(state.end().starts_again());
}

#[test]
fn a_setting_is_still_changed_after_a_restart() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let store = state.settings_store().unwrap();
    block_on(store.set_from_page("ui.theme", &json!("light"))).unwrap();
    block_on(state.close());

    let state = open(folder.path());
    assert_eq!(state.settings().theme, Theme::Light);
    assert_eq!(state.storage_error(), None);
}

#[test]
fn without_a_database_the_page_gets_the_defaults_and_the_reason() {
    let folder = TempDir::new().unwrap();
    std::fs::write(folder.path().join("moonreel.db"), "rubbish ".repeat(200)).unwrap();
    let state = open(folder.path());

    let answer = serde_json::to_value(bootstrap(&state)).unwrap();

    assert_eq!(answer["version"], "1.2.3");
    assert_eq!(answer["settings"]["ui.theme"], "dark");
    assert_eq!(answer["storage_error"]["code"], "storage.corrupt");
    let error = state.settings_store().err().unwrap();
    assert_eq!(error.code, "storage.corrupt");
}

#[test]
fn a_damaged_database_is_replaced_once_and_only_then() {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("moonreel.db");
    std::fs::write(&file, "rubbish ".repeat(200)).unwrap();
    std::fs::write(folder.path().join("moonreel.db.bak-1"), "a backup").unwrap();
    let state = open(folder.path());

    let answer = serde_json::to_value(bootstrap(&state)).unwrap();
    assert!(answer["backup_date"].as_i64().is_some_and(|date| date > 0));

    block_on(replace_damaged(&state, start_fresh)).unwrap();
    assert!(!file.exists());
    let refused = block_on(replace_damaged(&state, start_fresh)).unwrap_err();
    assert_eq!(refused.code, "app.internal");
}

#[test]
fn a_database_that_works_is_never_replaced() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());

    let refused = block_on(replace_damaged(&state, start_fresh)).unwrap_err();

    assert_eq!(refused.code, "app.internal");
    assert!(folder.path().join("moonreel.db").exists());
    assert_eq!(
        serde_json::to_value(bootstrap(&state))
            .unwrap()
            .get("backup_date"),
        None
    );
    block_on(state.close());
}

#[test]
fn a_replacement_that_failed_can_be_tried_again() {
    let folder = TempDir::new().unwrap();
    std::fs::write(folder.path().join("moonreel.db"), "rubbish ".repeat(200)).unwrap();
    let state = open(folder.path());

    // There is no backup.
    let failed = block_on(replace_damaged(&state, restore_backup)).unwrap_err();
    assert_eq!(failed.code, "storage.io");

    block_on(replace_damaged(&state, start_fresh)).unwrap();
}
