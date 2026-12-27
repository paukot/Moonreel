// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs;
use std::path::Path;
use std::process::Command;

use moonreel_downloads::{Trash, TrashError};
use tauri::async_runtime::block_on;
use tempfile::TempDir;

use super::DesktopTrash;

/// The trash of the user is not touched: the desktop library reads where it is from the
/// environment, once for each process, so the work is done in one of its own.
#[test]
fn a_file_goes_into_the_trash() {
    let home = TempDir::new().unwrap();
    fs::write(home.path().join("Show #1 ü.mp4"), "video").unwrap();
    let done = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "--ignored",
            "desktop::desktop_test::in_a_home_of_its_own",
        ])
        .env("HOME", home.path())
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&done.stdout);
    assert!(said.contains("1 passed"), "{said}");
    let trashed = home.path().join("data/Trash/files/Show #1 ü.mp4");
    assert_eq!(fs::read(trashed).unwrap(), b"video");
    assert!(!home.path().join("Show #1 ü.mp4").exists());
}

#[test]
#[ignore = "started by the test above"]
fn in_a_home_of_its_own() {
    let home = std::env::var("HOME").unwrap();
    let data = std::env::var("XDG_DATA_HOME").unwrap_or_default();
    // Started by hand, it does nothing.
    if !data.starts_with(&home) || !data.ends_with("/data") {
        return;
    }
    let file = Path::new(&home).join("Show #1 ü.mp4");
    let trash = |path| block_on(DesktopTrash.trash(path));
    assert_eq!(trash(&file), Ok(()));
    assert_eq!(trash(&file), Err(TrashError::Missing));
}
