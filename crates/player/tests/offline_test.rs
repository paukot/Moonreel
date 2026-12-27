// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic)]

//! Downloaded episodes in a session: they play without the engine.

mod support;

use moonreel_common::ids::{Mode, QualityPref};
use moonreel_player::port::PortEvent;
use moonreel_player::{LocalFile, PlaybackRequest, PlayerCommand, PlayerState, StartAt};
use support::{Stage, episode, request};

fn file(number: &str) -> LocalFile {
    LocalFile {
        path: format!("/videos/Big Show #{number}.mp4"),
        sidecar: Some(format!("/videos/Big Show #{number}.en.vtt")),
        has_subtitles: true,
        quality: "720p".into(),
        ..LocalFile::default()
    }
}

/// Without a connection, and with these episodes downloaded in this version.
fn offline(mode: Mode, downloaded: &[&str]) -> Stage {
    let stage = Stage::new();
    stage.engine().is_offline = true;
    for number in downloaded {
        let key = format!("{number} {mode:?}");
        let mut files = stage.store.files.lock().unwrap();
        files.insert(key, Some(file(number)));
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
    let stage = offline(Mode::Sub, &["1"]);
    let request = PlaybackRequest {
        start: StartAt::Seconds(40.0),
        ..request("1")
    };
    stage.play(request).await;
    stage.event(PortEvent::BufferedUntil(90.0)).await;

    let media = stage.port().loads[0].clone();
    assert_eq!(media.url, file("1").path);
    assert_eq!(
        (media.subtitle_url, media.is_file),
        (file("1").sidecar, true)
    );
    assert_eq!((media.start, media.referer, media.hls), (40.0, None, false));
    let now = stage.now();
    assert!(now.is_local_file && now.subtitles_available);
    assert_eq!((now.quality.as_str(), now.qualities.len()), ("720p", 0));
    assert_eq!(now.buffered_until, None);

    stage.plays(5).await;
    stage.written();
    stage.command(PlayerCommand::Stop).await;
    let written = stage.written();
    assert_eq!(
        written,
        ["7 ep 1 at 45", "7 ep 1 sat 5 s in mpv from a file"]
    );
    assert_eq!(stage.engine().resolves.len(), 0);
}

#[tokio::test(start_paused = true)]
async fn the_next_downloaded_episode_follows_without_a_connection() {
    let stage = offline(Mode::Sub, &["1", "2"]);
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
async fn the_end_of_a_downloaded_episode_does_not_wait_for_the_list() {
    let stage = offline(Mode::Sub, &["1", "2"]);
    stage.engine().is_offline = false;
    stage.engine().list_hangs.send_replace(true);
    stage.play(request("1")).await;
    assert_eq!(stage.engine().lists, 1);
    stage.ends().await;
    assert_eq!(stage.now().next_offer.unwrap().episode, episode("2"));
}

#[tokio::test(start_paused = true)]
async fn the_list_of_the_engine_takes_the_place_of_the_known_one() {
    let stage = offline(Mode::Sub, &["1"]);
    stage.engine().is_offline = false;
    stage.play(request("1")).await;
    assert!(stage.now().has_next);
    // Not downloaded, so it is streamed.
    stage.command(PlayerCommand::Next).await;
    stage.loaded().await;
    assert_eq!(stage.engine().resolves, ["7 2 Sub"]);
    assert!(!stage.now().is_local_file);
    assert_eq!(stage.now().quality, "1080p");
    // And back again.
    stage.command(PlayerCommand::Previous).await;
    stage.loaded().await;
    assert!(stage.now().is_local_file);
    assert_eq!(loaded(&stage).last(), Some(&file("1").path));
    assert_eq!(stage.engine().lists, 1);
}

#[tokio::test(start_paused = true)]
async fn a_file_that_is_gone_is_said_once_and_then_streamed() {
    let mut stage = Stage::new();
    let gone = ("1 Sub".to_owned(), None);
    stage.store.files.lock().unwrap().extend([gone]);
    stage.player.play(request("1"));
    stage.settle().await;
    assert_eq!(stage.error().as_deref(), Some("player.file_missing"));
    assert_eq!(stage.library_changes(), 1);
    assert_eq!(stage.engine().resolves.len(), 0);

    stage.play(request("1")).await;
    assert_eq!(stage.engine().resolves, ["7 1 Sub"]);
}

#[tokio::test(start_paused = true)]
async fn a_file_that_is_back_is_told_to_the_page() {
    let mut stage = Stage::new();
    let back = LocalFile {
        is_back: true,
        ..file("1")
    };
    let back = ("1 Sub".to_owned(), Some(back));
    stage.store.files.lock().unwrap().extend([back]);
    stage.play(request("1")).await;
    assert_eq!(stage.library_changes(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_broken_file_is_not_tried_again() {
    for (seconds, event) in [
        (0, PortEvent::Failed("for the test".into())),
        // Cut off in the middle.
        (40, PortEvent::EndOfFile),
    ] {
        let stage = offline(Mode::Sub, &["1", "2"]);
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
    // Kept as too short, and one of which nothing is known before it plays.
    for (length, starts) in [(Some(600.0), vec![0.0]), (None, vec![900.0, 0.0])] {
        let stage = offline(Mode::Sub, &["1", "2"]);
        let short = LocalFile {
            length,
            ..file("1")
        };
        let short = ("1 Sub".to_owned(), Some(short));
        stage.store.files.lock().unwrap().extend([short]);
        let request = PlaybackRequest {
            start: StartAt::Seconds(900.0),
            ..request("1")
        };
        stage.player.play(request);
        stage.settle().await;
        for start in starts.iter().copied() {
            stage.event(PortEvent::Loaded).await;
            // As mpv does it: at the end already, and then the length.
            stage
                .event(PortEvent::Position(f64::min(start, 600.0)))
                .await;
            stage.event(PortEvent::Duration(600.0)).await;
        }
        let loads: Vec<_> = stage.port().loads.iter().map(|media| media.start).collect();
        assert_eq!(loads, starts);
        let written = stage.written();
        assert!(!written.iter().any(|line| line.contains("watched")));

        // Now it is seen to its end.
        stage.event(PortEvent::Loaded).await;
        stage.event(PortEvent::Position(599.0)).await;
        stage.event(PortEvent::EndOfFile).await;
        let written = stage.written();
        assert!(written.iter().any(|line| line.contains("watched")));
        assert_eq!(stage.port().loads.len(), starts.len());
    }
}

#[tokio::test(start_paused = true)]
async fn another_quality_is_for_the_next_stream() {
    let stage = offline(Mode::Sub, &["1"]);
    stage.engine().is_offline = false;
    stage.play(request("1")).await;
    // Long enough for the links of a stream to be too old.
    stage.pass(700.0).await;
    let quality = QualityPref::Height(720);
    stage.command(PlayerCommand::SetQuality(quality)).await;
    assert_eq!(stage.port().loads.len(), 1);
    assert_eq!(stage.engine().resolves.len(), 0);
    assert_eq!(stage.now().quality_wanted, quality);
    stage.command(PlayerCommand::Next).await;
    stage.loaded().await;
    assert_eq!(stage.now().quality, "720p");
}

#[tokio::test(start_paused = true)]
async fn the_other_version_is_never_taken_unasked() {
    // Only the sub is there, and the dub is wanted: at the start.
    let stage = offline(Mode::Sub, &["1", "2", "3"]);
    let dub = |number| PlaybackRequest {
        mode: Mode::Dub,
        queue: ["1", "2", "3"].map(episode).to_vec(),
        ..request(number)
    };
    stage.player.play(dub("1"));
    stage.settle().await;
    assert_eq!(stage.error().as_deref(), Some("engine.network"));

    // And in a range whose first episode is there in the dub.
    let first = ("1 Dub".to_owned(), Some(file("1 dub")));
    stage.store.files.lock().unwrap().extend([first]);
    stage.play(dub("1")).await;
    stage.ends().await;
    stage.pass(10.0).await;
    assert_eq!(stage.error().as_deref(), Some("engine.network"));
    assert_eq!(stage.now().mode, Mode::Dub);
    assert!(stage.now().range.is_some());
    assert_eq!(loaded(&stage), [file("1 dub").path]);

    // The user takes the sub, and the session stays in it.
    let sub = PlaybackRequest {
        mode: Mode::Sub,
        ..dub("2")
    };
    stage.play(sub).await;
    stage.ends().await;
    stage.pass(10.0).await;
    stage.loaded().await;
    let now = stage.now();
    assert_eq!((now.episode, now.mode), (episode("3"), Mode::Sub));
}
