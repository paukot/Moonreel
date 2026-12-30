// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::{EpisodeNumber, Mode};
use moonreel_player::{Capabilities, PlayerSnapshot, PlayerState, StartAt};
use moonreel_storage::settings::Backend;
use tokio::sync::watch;

use super::{close_window, goes_on};
use crate::background::{Background, Input, Step};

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
        paused: false,
        volume: 100,
        muted: false,
        speed: 1.0,
        subtitles_available: false,
        subtitles_visible: true,
        start: StartAt::Beginning,
        next_offer: None,
        asks_if_watched: false,
        queue: Vec::new(),
        sleep: None,
        ending: None,
        segments: Vec::new(),
        skip_offer: None,
        offer_due: None,
        has_next: false,
        has_previous: false,
        range: None,
        error: None,
        tracks: Vec::new(),
        chapters: Vec::new(),
        audio_delay: 0.0,
        subtitle_delay: 0.0,
        subtitle_scale: 1.0,
        loop_file: false,
        deinterlace: false,
        hwdec_active: false,
        aspect_ratio: "-1".into(),
        video_zoom: 0.0,
        video_rotate: 0,
        stats: None,
    })
}

/// Nobody could see the video, or pause it, and a paused one would keep the app for good.
#[test]
fn a_video_in_the_window_ends_with_it() {
    let in_window = |state| {
        session(state).map(|session| PlayerSnapshot {
            backend: Backend::Embedded,
            ..session
        })
    };
    for state in [
        PlayerState::Playing,
        PlayerState::Paused,
        PlayerState::Ended,
    ] {
        let (_changes, snapshots) = watch::channel(in_window(state));
        assert_eq!(
            close_window(&mut Background::default(), &snapshots),
            [Step::Exit]
        );
        // What restarts the app has to know of it all the same.
        let now = snapshots.borrow();
        assert!(now.as_ref().is_some_and(PlayerSnapshot::ends_with_the_app));
    }
}

/// The session is looked at as the window closes, not before the tray was asked: an end up to
/// then is seen there, and a later one by the watch of the session.
#[test]
fn an_end_of_the_session_is_seen_by_one_of_the_two() {
    let playing = || watch::channel(session(PlayerState::Playing));
    let close = |background: &mut Background, snapshots| close_window(background, snapshots);

    // It ends while the tray is asked.
    let (changes, snapshots) = playing();
    changes.send_replace(session(PlayerState::Idle));
    assert_eq!(close(&mut Background::default(), &snapshots), [Step::Exit]);

    // It ends once the window is gone. The next episode is not the end.
    let (changes, snapshots) = playing();
    let mut background = Background::default();
    assert_eq!(close(&mut background, &snapshots), [Step::Hide]);
    for (state, expected) in [
        (PlayerState::Loading, Vec::new()),
        (PlayerState::Idle, vec![Step::Exit]),
    ] {
        changes.send_replace(session(state));
        let news = Input::Player(goes_on(&snapshots.borrow()));
        assert_eq!(background.step(news), expected);
    }
}

/// Each test of the runner has its own process, and after the first registration a signal only
/// tells: none of these ends it.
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
