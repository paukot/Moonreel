// SPDX-License-Identifier: GPL-3.0-or-later
//! What the start lets go, with the host's own parts.

use std::fs;

use moonreel_common::paths::AppPaths;
use moonreel_storage::DeleteAll;
use tauri::async_runtime::block_on;

use crate::state::state_test::Host;

/// The data and cache folders are links to a drive with other things on it, in folders that are
/// named as Moonreel's own are.
#[test]
fn what_is_not_moonreels_survives_a_start_behind_linked_folders() {
    let host = Host::new();
    let drive = host.path("drive");
    let mine = [
        "images/2024/photo.jpg",
        "images/ab/holiday.jpg",
        "scratch/notes.txt",
        "tools/ffmpeg/bin/ffmpeg",
        "tools/yt-dlp/notes/kept",
        "tools/.partial/mine/file",
        "secrets.json",
    ];
    for file in mine.map(|file| drive.join(file)) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "the user's").unwrap();
    }
    std::os::unix::fs::symlink(&drive, host.path("data")).unwrap();
    std::os::unix::fs::symlink(&drive, host.path("cache")).unwrap();
    let gone = || -> Vec<&str> {
        mine.into_iter()
            .filter(|file| !drive.join(file).exists())
            .collect()
    };

    let state = host.start_with_services();
    let catalog = state.shared_catalog().unwrap();
    // What the start does beside the window.
    block_on(catalog.tidy());
    assert_eq!(gone(), Vec::<&str>::new(), "after the start");
    block_on(catalog.clear_images()).unwrap();
    assert_eq!(gone(), Vec::<&str>::new(), "after clearing the pictures");
    block_on(state.close());

    let paths = AppPaths::new(
        host.path("data"),
        host.path("cache"),
        host.path("logs"),
        host.path("videos"),
    )
    .for_testing();
    let deletion = DeleteAll {
        paths: &paths,
        identifier: "dev.moonreel.client",
        home: None,
    };
    deletion.mark(Vec::new()).unwrap();
    assert_eq!(deletion.at_exit(), Some(Vec::new()));
    assert_eq!(gone(), Vec::<&str>::new(), "after deleting all data");
    assert!(!drive.join("moonreel.db").exists());
}
