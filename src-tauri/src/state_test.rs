// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_storage::settings::{SettingsDefaults, Theme};
use serde_json::json;
use tauri::async_runtime::block_on;
use tempfile::TempDir;

use crate::commands::app::bootstrap;
use crate::logging::Logging;
use crate::state::AppState;

fn open(folder: &Path) -> AppState {
    let defaults = SettingsDefaults {
        downloads_folder: "/videos/Moonreel".into(),
        pre_release: true,
    };
    let logging = Logging::start(folder, None);
    let database = folder.join("moonreel.db");
    block_on(AppState::open(&database, defaults, "1.2.3".into(), logging))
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
