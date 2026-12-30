// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Duration;

use moonreel_library::watcher::{LibraryWatcher, Pace};
use tempfile::TempDir;

#[tokio::test]
async fn watcher_fires_for_video_and_ignores_unrelated_files() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().to_path_buf();
    let pace = Pace {
        quiet: Duration::from_millis(60),
        ..Pace::default()
    };
    let (_watcher, mut rx) = LibraryWatcher::start(std::slice::from_ref(&root), pace).unwrap();

    // Unrelated text file should not trigger a rescan.
    std::fs::write(root.join("notes.txt"), b"hello").unwrap();
    let unexpected = tokio::time::timeout(Duration::from_millis(180), rx.recv()).await;
    assert!(
        unexpected.is_err(),
        "non-media file should not trigger watcher"
    );

    // A video file should trigger exactly one debounced signal.
    std::fs::write(root.join("Show - 01.mkv"), b"fake").unwrap();
    std::fs::write(root.join("Show - 01.en.ass"), b"sub").unwrap();
    let triggered = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await;
    assert!(triggered.is_ok(), "media file should trigger watcher");
}
