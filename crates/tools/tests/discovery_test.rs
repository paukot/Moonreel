// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use moonreel_tools::discovery::{Discovery, Origin, Tool, ToolState};
use moonreel_tools::managed::{ManagedTool, Program, Record, Store};
use moonreel_tools::process::Processes;
use moonreel_tools::version::Version;
use tempfile::TempDir;

/// Writes a program that prints `answer`, and adds a line to `<path>.calls` per run.
fn program(folder: &Path, name: &str, answer: &str) -> PathBuf {
    fs::create_dir_all(folder).unwrap();
    let path = folder.join(name);
    let calls = path.with_extension("calls");
    let script = format!("#!/bin/sh\necho run >> '{}'\n{answer}\n", calls.display());
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn calls(program: &Path) -> usize {
    fs::read_to_string(program.with_extension("calls"))
        .unwrap_or_default()
        .lines()
        .count()
}

fn discovery(root: &TempDir, folders: &[&str], user: &[(Tool, &Path)]) -> Discovery {
    let search_path = std::env::join_paths(folders.iter().map(|name| root.path().join(name)));
    Discovery::new(
        Processes::default(),
        search_path.unwrap(),
        Vec::new(),
        root.path().to_owned(),
        user_paths(user),
    )
}

fn user_paths(user: &[(Tool, &Path)]) -> HashMap<Tool, PathBuf> {
    user.iter()
        .map(|(tool, path)| (*tool, path.to_path_buf()))
        .collect()
}

fn path_of(state: &ToolState) -> &Path {
    state.path().unwrap()
}

#[tokio::test]
async fn the_users_path_comes_before_path() {
    let root = TempDir::new().unwrap();
    program(&root.path().join("bin"), "mpv", "echo mpv 0.40.0");
    let own = program(&root.path().join("own"), "my-mpv", "echo mpv 0.38.0");

    let state = discovery(&root, &["bin"], &[(Tool::Mpv, &own)])
        .find(Tool::Mpv)
        .await;

    let ToolState::Found(found) = state else {
        panic!("{state:?}")
    };
    assert_eq!(found.path, own);
    assert_eq!(found.origin, Origin::User);
    assert_eq!(found.version, Some(Version(0, 38, 0)));
}

#[tokio::test]
async fn a_copy_that_is_too_old_or_broken_is_passed_over() {
    let root = TempDir::new().unwrap();
    let own = program(&root.path().join("own"), "mpv", "exit 1");
    program(&root.path().join("old"), "mpv", "echo mpv 0.34.1");
    let good = program(&root.path().join("new"), "mpv", "echo mpv v0.41.0");

    let state = discovery(&root, &["old", "new"], &[(Tool::Mpv, &own)])
        .find(Tool::Mpv)
        .await;

    assert_eq!(path_of(&state), good);
}

#[tokio::test]
async fn only_old_copies_are_reported_as_too_old() {
    let root = TempDir::new().unwrap();
    let old = program(&root.path().join("bin"), "mpv", "echo mpv 0.34.1");

    let state = discovery(&root, &["bin"], &[]).find(Tool::Mpv).await;

    let ToolState::TooOld { found, minimum } = state else {
        panic!("{state:?}")
    };
    assert_eq!(found.path, old);
    assert_eq!(minimum, Version(0, 35, 0));
}

#[tokio::test]
async fn a_build_without_a_version_number_is_accepted() {
    let root = TempDir::new().unwrap();
    program(&root.path().join("bin"), "mpv", "echo mpv git-abcdef");

    let state = discovery(&root, &["bin"], &[]).find(Tool::Mpv).await;

    assert!(matches!(state, ToolState::Found(found) if found.version.is_none()));
}

#[tokio::test]
async fn curl_impersonate_follows_the_order_of_the_names() {
    let root = TempDir::new().unwrap();
    program(&root.path().join("a"), "curl_ff117", "echo curl 8.1.0");
    let first = program(&root.path().join("b"), "curl_chrome136", "echo curl 8.2.0");

    let state = discovery(&root, &["a", "b"], &[])
        .find(Tool::CurlImpersonate)
        .await;

    assert_eq!(path_of(&state), first);
}

#[tokio::test]
async fn the_shell_is_found_without_being_run() {
    let root = TempDir::new().unwrap();
    let sh = program(&root.path().join("bin"), "sh", "exit 2");

    let state = discovery(&root, &["bin"], &[]).find(Tool::Sh).await;

    assert_eq!(path_of(&state), sh);
    assert_eq!(calls(&sh), 0);
}

#[tokio::test]
async fn answers_are_kept_until_a_refresh() {
    let root = TempDir::new().unwrap();
    let discovery = discovery(&root, &["bin"], &[]);
    assert_eq!(discovery.find(Tool::Mpv).await, ToolState::Missing);

    let mpv = program(&root.path().join("bin"), "mpv", "echo mpv 0.41.0");
    assert_eq!(discovery.find(Tool::Mpv).await, ToolState::Missing);

    discovery.refresh(user_paths(&[])).await;
    assert_eq!(path_of(&discovery.find(Tool::Mpv).await), mpv);
    discovery.find(Tool::Mpv).await;
    assert_eq!(calls(&mpv), 1);
}

#[tokio::test]
async fn a_missing_folder_is_not_taken_for_a_missing_tool() {
    let root = TempDir::new().unwrap();
    let mpv = program(&root.path().join("bin"), "mpv", "echo mpv 0.41.0");
    let parent = root.path().join("cache");
    let discovery = Discovery::new(
        Processes::default(),
        root.path().join("bin").into(),
        Vec::new(),
        parent.join("scratch"),
        HashMap::new(),
    );

    // While a file is in the way the folder cannot be made. That answer is not kept.
    fs::write(&parent, "").unwrap();
    discovery.find(Tool::Mpv).await;

    fs::remove_file(&parent).unwrap();
    assert_eq!(path_of(&discovery.find(Tool::Mpv).await), mpv);
}

#[tokio::test]
async fn the_flatpak_of_mpv_is_asked_through_flatpak() {
    let root = TempDir::new().unwrap();
    let answer = r#"[ "$*" = "run io.mpv.Mpv --version" ] && echo mpv v0.42.0-dirty || exit 1"#;
    let flatpak = program(&root.path().join("bin"), "flatpak", answer);

    let discovery = discovery(&root, &["bin"], &[]);

    let ToolState::Found(found) = discovery.find(Tool::FlatpakMpv).await else {
        panic!("not found")
    };
    assert_eq!(found.path, flatpak);
    assert_eq!(found.version, Some(Version(0, 42, 0)));
    // The `mpv` in the Flatpak is no `mpv` of the system.
    assert_eq!(discovery.find(Tool::Mpv).await, ToolState::Missing);
}

#[tokio::test]
async fn flatpak_without_mpv_is_no_mpv() {
    let root = TempDir::new().unwrap();
    program(&root.path().join("bin"), "flatpak", "exit 1");

    let state = discovery(&root, &["bin"], &[]).find(Tool::FlatpakMpv).await;

    assert_eq!(state, ToolState::Missing);
}

/// The mpv that the AppImage carries is the last: after the system's and the Flatpak.
#[tokio::test]
async fn the_mpv_of_the_app_is_taken_when_there_is_no_other() {
    let root = TempDir::new().unwrap();
    program(&root.path().join("old"), "mpv", "echo mpv 0.34.1");
    let carried = program(&root.path().join("image"), "mpv", "echo mpv 0.35.1");
    let discovery = discovery(&root, &["old", "bin"], &[]).with_bundled_mpv(carried.clone());

    let (ToolState::Found(found), false) = discovery.mpv(false, false).await else {
        panic!("not found")
    };
    assert_eq!(found.path, carried);
    assert_eq!(found.origin, Origin::Bundled);
    // It is asked once, as every other copy is.
    discovery.mpv(false, false).await;
    assert_eq!(calls(&carried), 1);

    let flatpak = program(&root.path().join("bin"), "flatpak", "echo mpv 0.42.0");
    let (state, is_flatpak) = discovery.mpv(false, true).await;
    assert_eq!((path_of(&state), is_flatpak), (flatpak.as_path(), true));

    let system = program(&root.path().join("bin"), "mpv", "echo mpv 0.40.0");
    let (state, is_flatpak) = discovery.mpv(false, true).await;
    assert_eq!((path_of(&state), is_flatpak), (system.as_path(), false));
}

#[tokio::test]
async fn the_flatpak_setting_passes_over_the_mpv_of_the_app() {
    let root = TempDir::new().unwrap();
    let carried = program(&root.path().join("image"), "mpv", "echo mpv 0.35.1");
    let discovery = discovery(&root, &["bin"], &[]).with_bundled_mpv(carried);

    let (state, is_flatpak) = discovery.mpv(true, false).await;

    assert_eq!((state, is_flatpak), (ToolState::Missing, true));
}

#[tokio::test]
async fn syncplay_is_found_without_being_run_and_vlc_is_asked() {
    let root = TempDir::new().unwrap();
    let syncplay = program(&root.path().join("bin"), "syncplay", "exit 1");
    program(
        &root.path().join("bin"),
        "vlc",
        "echo VLC version 3.0.24 Vetinari",
    );

    let discovery = discovery(&root, &["bin"], &[]);

    assert_eq!(path_of(&discovery.find(Tool::Syncplay).await), syncplay);
    assert_eq!(calls(&syncplay), 0);
    let ToolState::Found(found) = discovery.find(Tool::Vlc).await else {
        panic!("not found")
    };
    assert_eq!(found.version, Some(Version(3, 0, 24)));
}

#[tokio::test]
async fn a_chosen_file_is_accepted_only_where_it_works_as_that_program() {
    let root = TempDir::new().unwrap();
    let own = root.path().join("own");
    let mpv = program(&own, "mpv", "echo mpv 0.38.0");
    let old = program(&own, "old-mpv", "echo mpv 0.30.0");
    let broken = program(&own, "broken", "exit 1");
    let syncplay = program(&own, "syncplay", "exit 1");
    let text = own.join("notes.txt");
    fs::write(&text, "no program").unwrap();
    // A working mpv on the search path does not speak for the chosen file.
    program(&root.path().join("bin"), "mpv", "echo mpv 0.40.0");
    let discovery = discovery(&root, &["bin"], &[]);

    assert!(discovery.accepts(Tool::Mpv, &mpv).await);
    for refused in [&old, &broken, &text, &own, &own.join("gone")] {
        assert!(!discovery.accepts(Tool::Mpv, refused).await, "{refused:?}");
    }
    assert!(discovery.accepts(Tool::Syncplay, &syncplay).await);
    assert!(!discovery.accepts(Tool::Syncplay, &text).await);
    assert!(!discovery.accepts(Tool::Syncplay, &own).await);
}

#[tokio::test]
async fn another_program_that_answers_with_a_number_is_not_that_player() {
    let root = TempDir::new().unwrap();
    let own = root.path().join("own");
    // As real builds answer, a fork and a Flatpak among them.
    let mpv = program(
        &own,
        "mpv",
        "echo 'mpv v0.42.0-dirty Copyright © 2000-2026'",
    );
    let vlc = program(&own, "vlc", "echo 'VLC version 3.0.24 Vetinari'");
    let other = program(&own, "ls", "echo 'ls (GNU coreutils) 9.7'");
    let silent = program(&own, "true", "exit 0");
    let discovery = discovery(&root, &[], &[]);

    assert!(discovery.accepts(Tool::Mpv, &mpv).await);
    assert!(discovery.accepts(Tool::Vlc, &vlc).await);
    for (tool, refused) in [
        (Tool::Mpv, &vlc),
        (Tool::Mpv, &other),
        (Tool::Mpv, &silent),
        (Tool::Vlc, &mpv),
        (Tool::Vlc, &silent),
    ] {
        assert!(
            !discovery.accepts(tool, refused).await,
            "{tool:?} {refused:?}"
        );
    }
}

#[tokio::test]
async fn a_program_is_a_whole_path_to_one_or_a_name_on_the_search_path() {
    let root = TempDir::new().unwrap();
    let player = program(&root.path().join("bin"), "player", "exit 0");
    let text = root.path().join("bin/notes");
    fs::write(&text, "no program").unwrap();
    let discovery = discovery(&root, &["bin"], &[]);

    assert!(discovery.is_program("player"));
    assert!(discovery.is_program(player.to_str().unwrap()));
    for refused in ["notes", "bin/player", "./player", "nothing", ""] {
        assert!(!discovery.is_program(refused), "{refused}");
    }
}

#[tokio::test]
async fn the_download_tools_are_asked_in_their_own_way() {
    let root = TempDir::new().unwrap();
    let bin = root.path().join("bin");
    program(&bin, "yt-dlp", "echo 2026.12.12");
    program(
        &bin,
        "ffmpeg",
        "[ \"$1\" = -version ] && echo ffmpeg version n9.1 Copyright",
    );
    let found = discovery(&root, &["bin"], &[]);
    for (tool, version) in [
        (Tool::YtDlp, Version(2026, 12, 12)),
        (Tool::Ffmpeg, Version(9, 1, 0)),
    ] {
        let state = found.find(tool).await;
        let ToolState::Found(found) = state else {
            panic!("{state:?}")
        };
        assert_eq!(found.version, Some(version));
    }

    let old = TempDir::new().unwrap();
    program(&old.path().join("bin"), "yt-dlp", "echo 2023.03.04");
    let state = discovery(&old, &["bin"], &[]).find(Tool::YtDlp).await;
    assert!(matches!(state, ToolState::TooOld { .. }), "{state:?}");

    let other = TempDir::new().unwrap();
    for answer in [
        "less 668 (PCRE2 regular expressions)",
        "",
        "2026",
        "2026.12.12 or so",
    ] {
        let wrong = program(
            &other.path().join("bin"),
            "yt-dlp",
            &format!("echo '{answer}'"),
        );
        let discovery = discovery(&other, &["bin"], &[]);
        assert!(!discovery.accepts(Tool::YtDlp, &wrong).await, "{answer:?}");
        assert_eq!(discovery.find(Tool::YtDlp).await, ToolState::Missing);
    }
}

/// A copy as Moonreel installs it.
fn managed(root: &TempDir, tool: ManagedTool, name: &str, answer: &str) -> (Store, PathBuf) {
    let store = Store::new(root.path().join("tools"));
    let staged = store.stage().unwrap();
    program(&staged.files(), name, answer);
    let record = Record {
        version: "1.0".into(),
        sha256: String::new(),
        bin: vec![Program {
            name: name.into(),
            path: name.into(),
        }],
        installed_at: 0,
    };
    store.commit(tool, staged, record).unwrap();
    let path = root.path().join("tools").join(tool.name());
    (store, path.join("1.0/files").join(name))
}

#[tokio::test]
async fn moonreels_own_copy_comes_after_those_of_the_system() {
    let root = TempDir::new().unwrap();
    let (store, own) = managed(
        &root,
        ManagedTool::Ffmpeg,
        "ffmpeg",
        "echo ffmpeg version 9.1",
    );
    let discovery = discovery(&root, &["bin"], &[]).with_managed(store);
    let ToolState::Found(found) = discovery.find(Tool::Ffmpeg).await else {
        panic!("it was not found");
    };
    assert_eq!((found.path, found.origin), (own.clone(), Origin::Managed));

    let old = program(
        &root.path().join("bin"),
        "ffmpeg",
        "echo ffmpeg version 4.4",
    );
    discovery.forget(Tool::Ffmpeg).await;
    assert_eq!(path_of(&discovery.find(Tool::Ffmpeg).await), own);

    program(old.parent().unwrap(), "ffmpeg", "echo ffmpeg version 7.1");
    discovery.forget(Tool::Ffmpeg).await;
    assert_eq!(path_of(&discovery.find(Tool::Ffmpeg).await), old);
}

#[tokio::test]
async fn a_curl_impersonate_that_the_script_passes_over_is_never_the_answer() {
    let root = TempDir::new().unwrap();
    const TOOL: Tool = Tool::CurlImpersonate;
    let answer = "echo curl 8.15.0";
    let (store, own) = managed(
        &root,
        ManagedTool::CurlImpersonate,
        "curl_chrome136",
        answer,
    );
    let chosen = program(&root.path().join("own"), "curl_chrome116", answer);
    let discovery = discovery(&root, &["bin"], &[(TOOL, &chosen)]).with_managed(store);
    let used = async || path_of(&discovery.find(TOOL).await).to_owned();
    assert_eq!(used().await, chosen);

    // Each is noticed without a new search.
    let bin = root.path().join("bin");
    let worse = program(&bin, "curl_ff117", answer);
    assert_eq!(used().await, chosen);
    let better = program(&bin, "curl_firefox135", answer);
    assert_eq!(used().await, better);
    assert_eq!(
        discovery.first_on_path(chosen.parent()),
        Some(better.clone())
    );

    // The script does not ask whether it works, and takes it before Moonreel's copy too.
    program(&bin, "curl_firefox135", "exit 1");
    discovery.forget(TOOL).await;
    assert_eq!(used().await, better);

    fs::remove_file(better).unwrap();
    assert_eq!(used().await, chosen);
    discovery.set_user_paths(HashMap::new()).await;
    assert_eq!(used().await, worse);
    program(&bin, "curl_ff117", "exit 1");
    discovery.forget(TOOL).await;
    assert_eq!(used().await, own);
}

#[tokio::test]
async fn system_only_passes_over_the_users_path_and_moonreels_copy() {
    let root = TempDir::new().unwrap();
    const TOOL: Tool = Tool::CurlImpersonate;
    let answer = "echo curl 8.15.0";
    let (store, own) = managed(
        &root,
        ManagedTool::CurlImpersonate,
        "curl_chrome136",
        answer,
    );
    let chosen = program(&root.path().join("own"), "curl_firefox135", answer);
    let discovery = discovery(&root, &["bin"], &[(TOOL, &chosen)]).with_managed(store);
    assert_eq!(path_of(&discovery.find(TOOL).await), chosen);

    discovery.set_system_only(TOOL, true).await;
    assert_eq!(discovery.find(TOOL).await, ToolState::Missing);
    let system = program(&root.path().join("bin"), "curl_ff117", answer);
    assert_eq!(path_of(&discovery.look(TOOL).await), system);

    discovery.set_system_only(TOOL, false).await;
    discovery.set_user_paths(HashMap::new()).await;
    fs::remove_file(system).unwrap();
    assert_eq!(path_of(&discovery.find(TOOL).await), own);
}
