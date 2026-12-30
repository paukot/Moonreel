// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic)]

//! Downloaded episodes in a session: they play without the engine.

mod support;

use moonreel_player::port::PortEvent;
use moonreel_player::{LocalFile, PlaybackRequest, PlayerCommand, PlayerState, StartAt};
use support::{Stage, episode, request};

fn file(number: &str) -> LocalFile {
    LocalFile {
        path: format!("/videos/Big Show #{number}.mp4"),
        sidecar: Some(format!("/videos/Big Show #{number}.en.vtt")),
        ..LocalFile::default()
    }
}

/// With these episodes in the library, and no others.
fn offline(downloaded: &[&str]) -> Stage {
    let stage = Stage::new();
    stage.store.files.lock().unwrap().clear();
    for number in downloaded {
        let mut files = stage.store.files.lock().unwrap();
        files.insert((*number).to_owned(), Some(file(number)));
    }
    let known = downloaded.iter().map(|number| episode(number)).collect();
    *stage.store.known.lock().unwrap() = known;
    stage
}

fn loaded(stage: &Stage) -> Vec<String> {
    let port = stage.port();
    port.loads.iter().map(|media| media.url.clone()).collect()
}

#[tokio::test(start_paused = true)]
async fn a_downloaded_episode_plays_without_the_engine() {
    let stage = offline(&["1"]);
    let request = PlaybackRequest {
        start: StartAt::Seconds(40.0),
        ..request("1")
    };
    stage.play(request).await;

    let media = stage.port().loads[0].clone();
    assert_eq!(media.url, file("1").path);
    assert_eq!(media.subtitle_url, file("1").sidecar);
    assert_eq!(media.start, 40.0);
    let now = stage.now();
    assert!(now.is_local_file && now.subtitles_available);

    stage.plays(5).await;
    stage.written();
    stage.command(PlayerCommand::Stop).await;
    let written = stage.written();
    assert_eq!(
        written,
        ["7 ep 1 at 45", "7 ep 1 sat 5 s in mpv from a file"]
    );
}

#[tokio::test(start_paused = true)]
async fn the_next_downloaded_episode_follows_without_a_connection() {
    let stage = offline(&["1", "2"]);
    stage.play(request("1")).await;
    assert!(stage.now().has_next);
    stage.ends().await;
    assert_eq!(stage.now().next_offer.unwrap().episode, episode("2"));
    stage.pass(10.0).await;
    stage.loaded().await;
    assert_eq!(loaded(&stage), [file("1").path, file("2").path]);
    stage.ends().await;
    assert_eq!((stage.state(), stage.error()), (PlayerState::Idle, None));
}

#[tokio::test(start_paused = true)]
async fn a_file_that_is_gone_reports_file_missing() {
    let mut stage = Stage::new();
    let gone = ("1".to_owned(), None);
    stage.store.files.lock().unwrap().extend([gone]);
    stage.player.play(request("1"));
    stage.settle().await;
    assert_eq!(stage.error().as_deref(), Some("player.file_missing"));
    assert_eq!(stage.library_changes(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_broken_file_is_not_tried_again() {
    for (seconds, event) in [
        (0, PortEvent::Failed("for the test".into())),
        // Cut off in the middle.
        (40, PortEvent::EndOfFile),
    ] {
        let stage = offline(&["1", "2"]);
        stage.play(request("1")).await;
        stage.plays(seconds).await;
        stage.event(event).await;
        assert_eq!(stage.error().as_deref(), Some("player.file_failed"));
        assert_eq!(stage.port().loads.len(), 1);
        let start = StartAt::Seconds(seconds.into());
        assert_eq!(stage.now().start, start);
        let written = stage.written();
        assert!(!written.iter().any(|line| line.contains("watched")));
    }
}

#[tokio::test(start_paused = true)]
async fn a_start_behind_the_end_of_the_file_is_the_beginning() {
    let stage = offline(&["1", "2"]);
    let request = PlaybackRequest {
        start: StartAt::Seconds(900.0),
        ..request("1")
    };
    stage.player.play(request);
    stage.settle().await;
    for start in [900.0, 0.0] {
        stage.event(PortEvent::Loaded).await;
        // As mpv does it: at the end already, and then the length.
        stage
            .event(PortEvent::Position(f64::min(start, 600.0)))
            .await;
        stage.event(PortEvent::Duration(600.0)).await;
    }
    let loads: Vec<_> = stage.port().loads.iter().map(|media| media.start).collect();
    assert_eq!(loads, [900.0, 0.0]);
    let written = stage.written();
    assert!(!written.iter().any(|line| line.contains("watched")));

    // Now it is seen to its end.
    stage.event(PortEvent::Loaded).await;
    stage.event(PortEvent::Position(599.0)).await;
    stage.event(PortEvent::EndOfFile).await;
    let written = stage.written();
    assert!(written.iter().any(|line| line.contains("watched")));
    assert_eq!(stage.port().loads.len(), 2);
}
