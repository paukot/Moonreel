// SPDX-License-Identifier: GPL-3.0-or-later
//! What the host adds to the checks of the settings table, on a machine with no player but
//! the made-up ones.

use moonreel_storage::settings::Backend;
use serde_json::{Value, json};
use tauri::async_runtime::block_on;

use crate::state::AppState;
use crate::state::state_test::Host;

fn set(state: &AppState, key: &str, value: Value) -> Result<(), String> {
    block_on(super::set(state, key, &value)).map_err(|error| error.code)
}

fn refused() -> Result<(), String> {
    Err("app.setting_invalid".into())
}

fn player(host: &Host, name: &str, version: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let path = host.path(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("#!/bin/sh\necho {version}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn path_of(state: &AppState, backend: Backend) -> Option<String> {
    let backends = block_on(state.player().unwrap().backends());
    let info = backends.into_iter().find(|info| info.backend == backend);
    info.and_then(|info| info.path)
}

#[test]
fn only_a_player_that_can_be_used_is_made_the_default() {
    let host = Host::new();
    player(&host, "bin/vlc", "VLC version 3.0.24");
    let state = host.start_with_services();

    for absent in ["mpv", "syncplay", "custom"] {
        let chosen = set(&state, "playback.default_backend", json!(absent));
        assert_eq!(chosen, refused(), "{absent}");
    }
    set(&state, "playback.default_backend", json!("embedded")).unwrap();
    assert_eq!(state.settings().default_backend, Backend::Embedded);
    set(&state, "playback.default_backend", json!("vlc")).unwrap();
    assert_eq!(state.settings().default_backend, Backend::Vlc);

    player(&host, "bin/sh", "");
    set(&state, "players.custom_command", json!(["sh", "{url}"])).unwrap();
    set(&state, "playback.default_backend", json!("custom")).unwrap();
    block_on(state.close());
}

#[test]
fn a_command_starts_with_a_program_there_is() {
    let host = Host::new();
    let state = host.start_with_services();

    let nothing = json!(["no-such-player", "{url}"]);
    assert_eq!(set(&state, "players.custom_command", nothing), refused());
    assert!(state.settings().custom_command.is_empty());
    set(&state, "players.custom_command", json!([])).unwrap();
    block_on(state.close());
}

#[test]
fn a_chosen_program_is_kept_only_if_it_works_and_is_not_listed_once_gone() {
    use moonreel_tools::discovery::Tool;

    let host = Host::new();
    let good = player(&host, "own/mpv", "mpv 0.40.0");
    let old = player(&host, "own/old-mpv", "mpv 0.30.0");
    let state = host.start_with_services();
    let choose = |path: &std::path::Path| {
        block_on(super::use_program(
            &state,
            "players.mpv_path",
            Tool::Mpv,
            path,
        ))
        .map_err(|error| error.code)
    };
    let good_text = good.to_str().unwrap().to_owned();

    assert_eq!(choose(&good).unwrap(), good_text);
    assert_eq!(state.settings().mpv_path, good_text);
    assert_eq!(path_of(&state, Backend::Mpv), Some(good_text.clone()));

    let folder = good.parent().unwrap().to_owned();
    for wrong in [old, folder, host.path("own/nothing")] {
        assert_eq!(
            choose(&wrong).unwrap_err(),
            "app.setting_invalid",
            "{wrong:?}"
        );
    }
    assert_eq!(state.settings().mpv_path, good_text);

    std::fs::remove_file(&good).unwrap();
    assert_eq!(path_of(&state, Backend::Mpv), None);
    // The empty value goes back to the one that is found.
    set(&state, "players.mpv_path", json!("")).unwrap();
    assert_eq!(state.settings().mpv_path, "");
    block_on(state.close());
}

#[test]
fn the_folder_watcher_hears_of_its_switch_however_it_is_turned() {
    let host = Host::new();
    let state = host.start_with_services();
    let key = "library.watch_folders";
    let changes = state.roots_changes();
    let first = *changes.borrow();

    let by_default = state.settings().library_watch_folders;
    set(&state, key, json!(!by_default)).unwrap();
    assert_eq!(*changes.borrow(), first + 1);
    set(&state, "library.auto_add", json!(false)).unwrap();
    assert_eq!(*changes.borrow(), first + 1);
    block_on(super::reset(&state, None)).unwrap();
    assert_eq!(*changes.borrow(), first + 2);
    block_on(state.close());
}
