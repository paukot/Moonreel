// SPDX-License-Identifier: GPL-3.0-or-later
//! "Delete all" from the command to the empty folders, on a temporary folder that stands for
//! the home folder.

use std::fs;

use moonreel_common::paths::AppPaths;
use moonreel_storage::settings::SettingsDefaults;
use serde_json::json;
use tauri::async_runtime::block_on;
use tempfile::TempDir;

use super::{ask_to_delete_everything, clear_metadata};
use crate::folders::Folders;
use crate::logging::Logging;
use crate::state::AppState;

#[test]
fn delete_all_asks_once_and_keeps_what_is_the_users() {
    let root = TempDir::new().unwrap();
    let home = fs::canonicalize(root.path()).unwrap();
    let data = home.join(".local/share/dev.moonreel.client");
    let downloads = data.join("my-videos");
    let paths = AppPaths::new(
        data.clone(),
        home.join(".cache/dev.moonreel.client"),
        data.join("logs"),
        home.join("Videos"),
    );
    paths.create().unwrap();
    let folders = Folders {
        paths,
        home: Some(home.clone()),
        identifier: "dev.moonreel.client".into(),
    };
    let defaults = SettingsDefaults {
        downloads_folder: home.join("Videos/Moonreel").to_string_lossy().into_owned(),
        pre_release: true,
    };
    let logging = Logging::start(folders.paths.logs(), Some(&home));
    let database = folders.paths.database();
    let state = block_on(AppState::open(&database, defaults, "1.2.3".into(), logging));
    let store = state.settings_store().unwrap();
    // A download folder that a user has put among Moonreel's own files.
    let folder = json!(downloads.to_string_lossy());
    block_on(store.set("downloads.folder", &folder)).unwrap();
    fs::create_dir_all(&downloads).unwrap();
    fs::write(downloads.join("Episode 1.mkv"), "video").unwrap();
    // Without a catalog there is nothing that could be cleared.
    assert!(block_on(clear_metadata(&state)).is_err());

    block_on(ask_to_delete_everything(&state, &folders)).unwrap();
    assert!(block_on(ask_to_delete_everything(&state, &folders)).is_err());
    // Nothing goes while the app runs.
    assert!(database.exists());

    block_on(state.close());
    assert_eq!(folders.delete_all().at_exit(), Some(Vec::new()));

    assert!(!database.exists());
    assert!(!folders.paths.logs().exists());
    assert!(!home.join(".cache/dev.moonreel.client").exists());
    assert!(downloads.join("Episode 1.mkv").exists());
}
