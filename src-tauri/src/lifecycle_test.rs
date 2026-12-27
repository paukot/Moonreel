// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::{EpisodeNumber, Mode, QualityPref};
use moonreel_player::{Capabilities, PlayerSnapshot, PlayerState, StartAt};
use moonreel_storage::settings::Backend;
use tauri::async_runtime::block_on;
use tokio::sync::watch;

use super::Background;

/// Of a player with a window of its own.
fn session(state: PlayerState) -> Option<PlayerSnapshot> {
    Some(PlayerSnapshot {
        session_id: 1,
        backend: Backend::Mpv,
        capabilities: Capabilities {
            control: true,
            ..Capabilities::default()
        },
        state,
        anilist_id: None,
        title: "A Show".into(),
        episode: EpisodeNumber("1".into()),
        mode: Mode::Sub,
        is_local_file: false,
        position: 0.0,
        duration: None,
        buffered_until: None,
        paused: false,
        volume: 100,
        muted: false,
        speed: 1.0,
        subtitles_available: false,
        subtitles_visible: true,
        quality: String::new(),
        qualities: Vec::new(),
        quality_fallback: false,
        quality_wanted: QualityPref::Best,
        start: StartAt::Beginning,
        next_offer: None,
        asks_if_watched: false,
        segments: Vec::new(),
        skip_offer: None,
        offer_due: None,
        has_next: false,
        has_previous: false,
        range: None,
        error: None,
    })
}

#[test]
fn a_window_without_a_session_really_closes() {
    for over in [None, session(PlayerState::Idle)] {
        let (_changes, snapshots) = watch::channel(over);
        let background = Background::default();
        assert!(!background.enter(&snapshots));
        assert!(!background.is_on());
    }
}

#[test]
fn the_app_ends_with_the_session_that_outlived_its_window() {
    let (changes, snapshots) = watch::channel(session(PlayerState::Playing));
    let background = Background::default();
    assert!(background.enter(&snapshots));

    block_on(async {
        let playing = async {
            // The next episode is not the end.
            for state in [PlayerState::Ended, PlayerState::Loading, PlayerState::Idle] {
                changes.send_replace(session(state));
                tokio::task::yield_now().await;
            }
        };
        tokio::join!(background.until_over(snapshots), playing);
    });
}

#[test]
fn a_window_that_is_there_again_keeps_the_app() {
    let (changes, snapshots) = watch::channel(session(PlayerState::Playing));
    let background = Background::default();
    background.enter(&snapshots);
    background.leave();

    block_on(async {
        let mut until_over = Box::pin(background.until_over(snapshots));
        changes.send_replace(session(PlayerState::Idle));
        tokio::select! {
            biased;
            () = &mut until_over => panic!("the window is still there"),
            () = tokio::task::yield_now() => {}
        }
    });
}

/// Each test of the runner has its own process, and after the first registration a signal only
/// tells: none of these ends it.
#[cfg(unix)]
#[tokio::test]
async fn the_signals_that_ask_the_app_to_end_are_heard() {
    for (flag, name) in [("-TERM", "SIGTERM"), ("-HUP", "SIGHUP"), ("-INT", "SIGINT")] {
        let heard = super::end_signal().unwrap();
        let sent = std::process::Command::new("kill")
            .args([flag, &std::process::id().to_string()])
            .status()
            .unwrap();
        assert!(sent.success());
        assert_eq!(heard.await, name);
    }
}
