// SPDX-License-Identifier: GPL-3.0-or-later
//! What the host adds to the checks of the settings table, on a machine with no player but
//! the made-up ones.

use moonreel_storage::settings::Backend;
use serde_json::{Value, json};
use tauri::async_runtime::block_on;

use crate::engine::engine_test::Host;
use crate::state::AppState;

fn set(state: &AppState, key: &str, value: Value) -> Result<(), String> {
    block_on(super::set(state, key, &value)).map_err(|error| error.code)
}

fn refused() -> Result<(), String> {
    Err("app.setting_invalid".into())
}

#[cfg(unix)]
fn player(host: &Host, name: &str, version: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let path = host.path(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("#!/bin/sh\necho {version}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[cfg(unix)]
fn path_of(state: &AppState, backend: Backend) -> Option<String> {
    let backends = block_on(state.player().unwrap().backends());
    let info = backends.into_iter().find(|info| info.backend == backend);
    info.and_then(|info| info.path)
}

#[cfg(unix)]
#[test]
fn only_a_player_that_can_be_used_is_made_the_default() {
    let host = Host::new();
    player(&host, "bin/vlc", "VLC version 3.0.24");
    let state = host.start_with_services();

    for absent in ["mpv", "syncplay", "custom", "embedded"] {
        let chosen = set(&state, "playback.default_backend", json!(absent));
        assert_eq!(chosen, refused(), "{absent}");
    }
    set(&state, "playback.default_backend", json!("vlc")).unwrap();
    assert_eq!(state.settings().default_backend, Backend::Vlc);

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

#[cfg(unix)]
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
fn a_chosen_folder_is_where_new_downloads_go() {
    let host = Host::new();
    let state = host.start_with_services();
    let folder = host.path("other videos");
    let text = folder.to_str().unwrap();
    for key in super::FOLDERS {
        assert_eq!(
            block_on(super::use_folder(&state, key, &folder)).unwrap(),
            text
        );
        // The page cannot name one.
        assert_eq!(set(&state, key, json!("/etc")), refused());
    }
    assert_eq!(state.settings().downloads_folder, text);
    assert_eq!(state.settings().downloads_temp_dir, text);
    block_on(state.close());
}

/// Only an `e2e` build asks servers of the test.
#[cfg(feature = "e2e")]
mod pin {
    use std::io::{ErrorKind, Read, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::sync::mpsc;
    use std::thread;

    use moonreel_updates::SignedBy;
    use moonreel_updates::testing::ThrowawayKeys;
    use serde_json::json;
    use tauri::async_runtime::block_on;

    use crate::commands::setup;
    use crate::engine::engine_test::{Host, fake_pack};
    use crate::overrides::Overrides;
    use crate::start::go_on;

    fn asked_on(listener: &TcpListener) -> TcpStream {
        let (mut stream, _) = listener.accept().unwrap();
        assert!(stream.read(&mut [0; 4096]).unwrap() > 0);
        stream
    }

    /// A list that is not there for the first who asks, and that keeps the second waiting: the
    /// test gets the connection of that one.
    fn a_list_that_is_held() -> (SocketAddr, mpsc::Receiver<()>, mpsc::Receiver<TcpStream>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (answered, first) = mpsc::channel();
        let (held, second) = mpsc::channel();
        thread::spawn(move || {
            let missing =
                "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
            asked_on(&listener).write_all(missing.as_bytes()).unwrap();
            answered.send(()).unwrap();
            held.send(asked_on(&listener)).unwrap();
        });
        (address, first, second)
    }

    #[test]
    fn a_pin_that_goes_with_all_settings_looks_for_the_newest_pack_beside_the_answer() {
        let host = Host::new();
        let keys = ThrowawayKeys::default();
        let (address, first, second) = a_list_that_is_held();
        let bundled = fake_pack(&host.path("fake"), |_| {});
        let state = host.start(&Overrides {
            manifest: Some(address),
            manifest_key: Some(keys.line(SignedBy::Current)),
            ..host.overrides(Some(bundled))
        });
        let store = state.settings_store().unwrap();
        block_on(store.set("engine.pinned_pack", &json!("5.2.4-e2e-1"))).unwrap();
        block_on(state.apply_settings());
        go_on(&state, || {});
        block_on(setup::accept_notice(&state)).unwrap();
        // The look of the start.
        first.recv().unwrap();

        // One page of the settings leaves the pin.
        let page = serde_json::from_value(json!("advanced")).unwrap();
        block_on(super::super::reset(&state, Some(page))).unwrap();
        assert!(state.settings().engine_pinned_pack.is_some());

        block_on(super::super::reset(&state, None)).unwrap();
        assert_eq!(state.settings().engine_pinned_pack, None);

        // The answer is there and the app still waits for the list.
        let held = second.recv().unwrap();
        held.set_nonblocking(true).unwrap();
        let waiting = held.peek(&mut [0]).map_err(|error| error.kind());
        assert_eq!(waiting, Err(ErrorKind::WouldBlock));
        block_on(state.close());
    }
}
