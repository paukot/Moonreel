// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs;

use tempfile::TempDir;

use crate::job::Tool;
use crate::parts::{Cut, Origin, Parts, folder_of};

fn origin(server: &str) -> Origin {
    Origin {
        server: server.into(),
        quality: "1080p".into(),
        tool: Tool::YtDlp,
        hls: true,
    }
}

async fn open(root: &TempDir, created_at: i64) -> Parts {
    let folder = folder_of(&root.path().to_string_lossy(), 5);
    Parts::open(folder, created_at).await.unwrap()
}

fn put(parts: &Parts, name: &str, text: &str) {
    fs::write(parts.folder().join(name), text).unwrap();
}

fn names(parts: &Parts) -> Vec<String> {
    let entries = fs::read_dir(parts.folder()).unwrap();
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// A job that was stopped in the middle of `origin("a")`.
async fn begun(root: &TempDir) -> Parts {
    let parts = open(root, 1).await;
    assert!(!parts.prepare(origin("a")).await.unwrap());
    parts.put_cut(Cut::Fragments(150)).await.unwrap();
    put(&parts, "video.mp4.part", "bytes");
    put(&parts, "video.mp4.ytdl", "{}");
    parts
}

#[tokio::test]
async fn parts_of_the_same_origin_are_gone_on_with() {
    let root = TempDir::new().unwrap();
    drop(begun(&root).await);

    let parts = open(&root, 1).await;

    assert!(parts.prepare(origin("a")).await.unwrap());
    assert_eq!(parts.cut().await, Some(Cut::Fragments(150)));
    assert!(names(&parts).contains(&"video.mp4.part".into()));
}

#[tokio::test]
async fn parts_of_anything_else_are_deleted() {
    let quality = Origin {
        quality: "720p".into(),
        ..origin("a")
    };
    let ffmpeg = Origin {
        tool: Tool::Ffmpeg,
        ..origin("a")
    };
    for other in [origin("b"), quality, ffmpeg] {
        let root = TempDir::new().unwrap();
        let parts = begun(&root).await;
        assert!(!parts.prepare(other.clone()).await.unwrap(), "{other:?}");
        assert_eq!(names(&parts), ["lock", "parts.json"]);
        assert_eq!(parts.cut().await, None);
    }
}

#[tokio::test]
async fn parts_without_a_state_that_can_be_read_are_deleted() {
    for state in [None, Some(""), Some("{\"downloader\": {\"cur")] {
        let root = TempDir::new().unwrap();
        let parts = begun(&root).await;
        match state {
            Some(text) => put(&parts, "video.mp4.ytdl", text),
            None => fs::remove_file(parts.folder().join("video.mp4.ytdl")).unwrap(),
        }
        assert!(!parts.prepare(origin("a")).await.unwrap(), "{state:?}");
        assert_eq!(names(&parts), ["lock", "parts.json"]);
    }
}

#[tokio::test]
async fn parts_that_nobody_knows_the_cut_of_are_deleted() {
    let root = TempDir::new().unwrap();
    let parts = open(&root, 1).await;
    parts.prepare(origin("a")).await.unwrap();
    put(&parts, "video.mp4.part", "bytes");
    put(&parts, "video.mp4.ytdl", "{}");
    assert!(!parts.prepare(origin("a")).await.unwrap());
    assert_eq!(names(&parts), ["lock", "parts.json"]);
}

#[tokio::test]
async fn a_single_file_goes_on_without_a_state() {
    let root = TempDir::new().unwrap();
    let file = Origin {
        hls: false,
        ..origin("a")
    };
    let parts = open(&root, 1).await;
    parts.prepare(file.clone()).await.unwrap();
    put(&parts, "video.mp4.part", "bytes");
    assert!(parts.prepare(file).await.unwrap());
}

#[tokio::test]
async fn what_a_job_with_the_same_number_left_is_deleted() {
    let root = TempDir::new().unwrap();
    drop(begun(&root).await);
    assert_eq!(names(&open(&root, 2).await), ["lock"]);
}

#[tokio::test(start_paused = true)]
async fn a_folder_that_somebody_still_writes_to_is_replaced() {
    let root = TempDir::new().unwrap();
    let leftover = begun(&root).await;
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(leftover.folder().join("video.mp4.part"))
        .unwrap();

    let parts = open(&root, 1).await;

    std::io::Write::write_all(&mut file, b"more").unwrap();
    assert_eq!(names(&parts), ["lock"]);
}
