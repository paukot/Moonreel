// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic)]

//! The playback session against a made-up player, on a paused clock.

mod support;

use std::collections::BTreeMap;

use moonreel_common::error::ErrorParam;
use moonreel_common::ids::{AnilistId, QualityPref};
use moonreel_common::toast::{Toast, ToastLevel};
use moonreel_engine::{EngineError, StartedBy, WantedShow};
use moonreel_player::media_controls::MediaKey;
use moonreel_player::port::{PortCommand, PortEvent};
use moonreel_player::segments::SkipSegment;
use moonreel_player::{
    Capabilities, NextOffer, PlaybackRequest, PlayerCommand, PlayerEvent, PlayerState, StartAt,
    Unavailable,
};
use moonreel_storage::settings::{Backend, ResumePolicy};
use moonreel_storage::{EpisodeProgress, SegmentKind};
use support::{LOCAL, SHOW, Stage, episode, request, segment};

fn at(position: f64, watched: bool) -> EpisodeProgress {
    EpisodeProgress {
        seconds: position,
        duration: Some(100.0),
        watched,
        watched_at: None,
    }
}

fn starting_at(start: StartAt) -> PlaybackRequest {
    PlaybackRequest {
        start,
        ..request("2")
    }
}

fn unmatched() -> PlaybackRequest {
    PlaybackRequest {
        show: WantedShow::Local(LOCAL),
        ..request("2")
    }
}

const NOTHING: [&str; 0] = [];

// The steps

#[tokio::test(start_paused = true)]
async fn an_episode_goes_through_every_state() {
    let stage = Stage::new();
    let snapshots = stage.player.snapshots();
    assert_eq!(*snapshots.borrow(), None);

    stage.engine().hangs.send_replace(true);
    let id = stage.player.play(request("2"));
    stage.settle().await;
    let now = stage.now();
    assert_eq!((now.session_id, now.state), (id, PlayerState::Resolving));
    assert_eq!(now.anilist_id, Some(SHOW));
    assert_eq!(now.capabilities, Capabilities::default());

    stage.engine().hangs.send_replace(false);
    stage.settle().await;
    let now = stage.now();
    assert_eq!(now.state, PlayerState::Loading);
    assert_eq!((&*now.quality, now.quality_fallback), ("1080p", false));
    assert_eq!(now.qualities, ["1080p", "720p"]);
    assert!(now.capabilities.control);
    assert!(!now.has_next);

    stage.loaded().await;
    let now = stage.now();
    assert_eq!(now.duration, Some(100.0));
    assert!(now.has_next && now.has_previous);

    stage.event(PortEvent::Buffering(true)).await;
    assert_eq!(stage.state(), PlayerState::Buffering);
    stage.event(PortEvent::Buffering(false)).await;
    stage.event(PortEvent::Paused(true)).await;
    assert_eq!(stage.state(), PlayerState::Paused);

    stage.command(PlayerCommand::Stop).await;
    let now = stage.now();
    assert_eq!((now.session_id, now.state), (id, PlayerState::Idle));
    assert_eq!(now.capabilities, Capabilities::default());
    assert_eq!(stage.asked(), ["stop"]);
    assert_eq!(stage.engine().resolves, ["7 2 Sub"]);
}

#[tokio::test(start_paused = true)]
async fn the_player_gets_the_link_and_the_settings() {
    let stage = Stage::new();
    {
        let mut settings = stage.settings();
        settings.volume = 40;
        settings.speed = 1.25;
        settings.subtitles = false;
        settings.subtitle_scale = 1.5;
    }
    stage.play(request("2.5")).await;

    let port = stage.port();
    let [media] = &port.loads[..] else {
        panic!("one load was expected");
    };
    assert_eq!(media.title, "Big Show Episode 2.5");
    assert_eq!(media.url, "https://example.invalid/1/1080p");
    assert_eq!((media.volume, media.speed), (40, 1.25));
    assert_eq!(
        (media.subtitles_visible, media.subtitle_scale),
        (false, 1.5)
    );
    assert_eq!(
        (media.start, media.paused, media.muted),
        (0.0, false, false)
    );
}

#[tokio::test(start_paused = true)]
async fn an_error_of_the_engine_is_passed_on_until_it_is_dismissed() {
    let stage = Stage::new();
    stage
        .engine()
        .failures
        .push_back(EngineError::NoValidSources);
    stage.player.play(request("2"));
    stage.settle().await;

    assert_eq!(stage.state(), PlayerState::Error);
    assert_eq!(stage.error().as_deref(), Some("engine.no_valid_sources"));
    assert_eq!(stage.port().loads.len(), 0);
    assert_eq!(stage.written(), NOTHING);

    stage.command(PlayerCommand::Pause).await;
    assert_eq!(stage.state(), PlayerState::Error);
    stage.command(PlayerCommand::Stop).await;
    assert_eq!((stage.state(), stage.error()), (PlayerState::Idle, None));
}

#[tokio::test(start_paused = true)]
async fn a_panic_ends_the_session_and_not_the_player() {
    let stage = Stage::new();
    stage.engine().panics = true;
    stage.player.play(request("1"));
    stage.settle().await;
    assert_eq!(stage.error().as_deref(), Some("app.internal"));

    stage.engine().panics = false;
    stage.play(request("1")).await;
}

#[tokio::test(start_paused = true)]
async fn an_answer_without_links_ends_the_session_and_not_the_player() {
    let stage = Stage::new();
    stage.engine().gives_no_links = true;
    stage.player.play(request("1"));
    stage.settle().await;
    assert_eq!(stage.error().as_deref(), Some("engine.no_valid_sources"));

    stage.engine().gives_no_links = false;
    stage.play(request("1")).await;
}

// One session at a time, and Stop in every state

#[tokio::test(start_paused = true)]
async fn stopping_while_resolving_ends_the_engine_run() {
    let stage = Stage::new();
    stage.engine().hangs.send_replace(true);
    stage.player.play(request("1"));
    stage.settle().await;
    assert_eq!(stage.engine().cancelled, 0);

    stage.command(PlayerCommand::Stop).await;

    assert_eq!(stage.state(), PlayerState::Idle);
    assert_eq!(stage.engine().cancelled, 1);
    assert_eq!(stage.port().loads.len(), 0);
    assert_eq!(stage.written(), NOTHING);
}

#[tokio::test(start_paused = true)]
async fn stopping_works_while_a_player_starts_and_when_it_hangs() {
    let stage = Stage::new();
    stage.port().start_hangs = true;
    stage.player.play(request("1"));
    stage.settle().await;
    assert_eq!(stage.state(), PlayerState::Loading);

    stage.port().hangs = true;
    stage.player.command(PlayerCommand::Stop);
    stage.pass(2.1).await;

    assert_eq!(stage.state(), PlayerState::Idle);
    assert_eq!(stage.asked(), ["stop"]);
}

#[tokio::test(start_paused = true)]
async fn a_new_session_ends_the_old_one_first() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.event(PortEvent::Position(40.0)).await;
    let old = stage.port().events.clone().unwrap();
    let first = stage.now().session_id;
    stage.written();

    stage.play(request("3")).await;

    assert_eq!(stage.written(), ["7 ep 1 at 40", "7 ep 1 sat 0 s in mpv"]);
    assert_eq!(stage.asked(), ["stop"]);
    let now = stage.now();
    assert_eq!((now.position, &*now.episode.0), (0.0, "3"));
    assert_ne!(now.session_id, first);
    // The end of the replaced file arrives after the new load.
    assert!(old.send(PortEvent::EndOfFile).is_err());
}

#[tokio::test(start_paused = true)]
async fn closing_saves_and_ends_the_player() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.event(PortEvent::Position(40.0)).await;

    stage.player.close().await;

    assert_eq!(stage.written(), ["7 ep 1 at 40", "7 ep 1 sat 0 s in mpv"]);
    assert_eq!(stage.asked(), ["stop", "quit"]);
    assert_eq!(stage.state(), PlayerState::Idle);
    // Too late, and nothing waits for ever.
    stage.player.play(request("2"));
    stage.player.close().await;
    assert_eq!(stage.port().loads.len(), 1);
}

/// A frozen player leaves every command without an answer.
#[tokio::test(start_paused = true)]
async fn closing_saves_before_it_waits_for_a_player() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.event(PortEvent::Position(40.0)).await;
    stage.port().hangs = true;
    for volume in 0..10 {
        stage.player.command(PlayerCommand::SetVolume(volume));
    }
    stage.settle().await;
    assert_eq!(stage.written(), NOTHING);

    let before = tokio::time::Instant::now();
    tokio::join!(stage.player.close(), async {
        stage.settle().await;
        assert_eq!(stage.written(), ["7 ep 1 at 40", "7 ep 1 sat 0 s in mpv"]);
    });

    // Only the stop was waited for.
    assert!(before.elapsed().as_secs_f64() < 2.1);
    assert_eq!(stage.asked(), ["Volume(0)", "stop", "quit"]);
}

#[tokio::test(start_paused = true)]
async fn a_frozen_player_holds_up_the_commands_behind_only_once() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.port().hangs = true;
    for volume in 0..10 {
        stage.player.command(PlayerCommand::SetVolume(volume));
    }
    stage.pass(2.1).await;
    assert_eq!(stage.asked(), ["Volume(0)"]);

    // It may have come to itself.
    stage.port().hangs = false;
    stage.command(PlayerCommand::SetVolume(50)).await;
    assert_eq!(stage.asked(), ["Volume(50)"]);
}

// Only the user's commands are left out: the file of the last episode has to go.
#[tokio::test(start_paused = true)]
async fn a_frozen_player_is_still_told_to_drop_the_last_episode() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.loaded().await;
    stage.asked();
    stage.port().hangs = true;
    stage.player.command(PlayerCommand::SetVolume(40));
    stage.player.command(PlayerCommand::Next);
    stage.pass(4.1).await;
    assert_eq!(stage.asked(), ["Volume(40)", "Unload"]);
}

#[tokio::test(start_paused = true)]
async fn closing_ends_a_run_of_the_engine() {
    let stage = Stage::new();
    stage.engine().hangs.send_replace(true);
    stage.player.play(request("1"));
    stage.settle().await;

    stage.player.close().await;

    assert_eq!(stage.engine().cancelled, 1);
}

#[tokio::test(start_paused = true)]
async fn a_session_outlives_the_window_with_a_player_of_its_own() {
    let stage = Stage::new();
    stage.engine().hangs.send_replace(true);
    stage.player.play(request("1"));
    stage.settle().await;
    assert!(!stage.now().outlives_the_window());
    assert!(stage.now().ends_with_the_app(), "it is being opened");

    stage.engine().hangs.send_replace(false);
    stage.settle().await;
    assert_eq!(stage.state(), PlayerState::Loading);
    assert!(stage.now().ends_with_the_app());
    stage.loaded().await;
    assert!(stage.now().outlives_the_window() && stage.now().ends_with_the_app());

    // Between two episodes too.
    stage.engine().hangs.send_replace(true);
    stage.command(PlayerCommand::Next).await;
    assert_eq!(stage.state(), PlayerState::Resolving);
    assert!(stage.now().outlives_the_window());
    stage.engine().hangs.send_replace(false);
    stage.settle().await;

    stage.event(PortEvent::ControlLost).await;
    assert!(stage.now().outlives_the_window());
    stage.command(PlayerCommand::Stop).await;
    assert!(!stage.now().outlives_the_window() && !stage.now().ends_with_the_app());
}

#[tokio::test(start_paused = true)]
async fn a_dropped_player_saves_and_stops() {
    let Stage {
        player,
        engine: _engine,
        ports,
        store,
        told: _told,
        ..
    } = {
        let stage = Stage::new();
        stage.play(request("1")).await;
        stage.event(PortEvent::Position(12.0)).await;
        stage
    };
    drop(player);
    tokio::time::sleep(std::time::Duration::from_millis(1)).await;

    assert_eq!(ports[0].state.lock().unwrap().asked, ["stop"]);
    assert!(
        store
            .written
            .lock()
            .unwrap()
            .contains(&"7 ep 1 at 12".into())
    );
}

// Resuming

#[tokio::test(start_paused = true)]
async fn the_start_is_the_one_that_was_asked_for() {
    let rows = [
        (StartAt::Beginning, Some(at(60.0, false)), 0.0),
        (StartAt::Resume, Some(at(60.0, false)), 60.0),
        // An episode can be watched again.
        (StartAt::Resume, Some(at(60.0, true)), 60.0),
        (StartAt::Resume, Some(at(30.0, false)), 0.0),
        (StartAt::Resume, Some(at(90.0, true)), 0.0),
        (StartAt::Resume, None, 0.0),
        (StartAt::Seconds(12.5), Some(at(60.0, false)), 12.5),
        (StartAt::Seconds(-3.0), None, 0.0),
    ];
    for (start, saved, expected) in rows {
        let stage = Stage::new();
        if let Some(saved) = saved {
            stage
                .store
                .progress
                .lock()
                .unwrap()
                .insert("2".into(), saved);
        }
        stage.play(starting_at(start)).await;
        assert_eq!(stage.port().loads[0].start, expected, "{start:?}");
    }
}

// Saving

#[tokio::test(start_paused = true)]
async fn the_position_is_saved_every_5_s_while_it_plays() {
    let mut stage = Stage::new();
    stage.play(request("1")).await;
    stage.told();

    for second in 1..=11 {
        stage.pass(0.999).await;
        stage.event(PortEvent::Position(f64::from(second))).await;
    }
    let saved = stage.written();
    assert_eq!(saved.len(), 2, "{saved:?}");
    assert_eq!(stage.library_changes(), 0);

    stage.event(PortEvent::Paused(true)).await;
    assert_eq!(stage.written(), ["7 ep 1 at 11"]);
    assert_eq!(stage.library_changes(), 1);
    stage.pass(60.0).await;
    assert_eq!(stage.written(), NOTHING);

    stage.event(PortEvent::Seeked(70.0)).await;
    assert_eq!(stage.written(), ["7 ep 1 at 70"]);
    assert_eq!(stage.library_changes(), 1);

    // The pause does not count as watched time.
    stage.command(PlayerCommand::Stop).await;
    assert_eq!(stage.written(), ["7 ep 1 at 70", "7 ep 1 sat 11 s in mpv"]);
    assert_eq!(stage.library_changes(), 1);
}

#[tokio::test(start_paused = true)]
async fn an_episode_that_never_showed_a_picture_leaves_no_trace() {
    let stage = Stage::new();
    stage.player.play(starting_at(StartAt::Seconds(50.0)));
    stage.settle().await;
    assert_eq!(stage.state(), PlayerState::Loading);
    stage.command(PlayerCommand::Stop).await;
    assert_eq!(stage.written(), NOTHING);
}

#[tokio::test(start_paused = true)]
async fn the_page_hears_of_a_moving_position_once_a_second() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    let mut snapshots = stage.player.snapshots();
    snapshots.mark_unchanged();

    let mut told = 0;
    for tenth in 1..=30 {
        stage.pass(0.099).await;
        stage
            .event(PortEvent::Position(f64::from(tenth) / 10.0))
            .await;
        told += usize::from(snapshots.has_changed().unwrap());
        snapshots.mark_unchanged();
    }
    assert!((2..=3).contains(&told), "{told}");

    // A pause says at once where it is.
    stage.event(PortEvent::Paused(true)).await;
    assert_eq!(stage.now().position, 3.0);
}

#[tokio::test(start_paused = true)]
async fn volume_is_kept_for_later_and_speed_only_when_wanted() {
    for remember in [false, true] {
        let stage = Stage::new();
        stage.settings().remember_speed = remember;
        stage.play(request("1")).await;
        stage.event(PortEvent::Volume(55)).await;
        stage.event(PortEvent::Speed(1.5)).await;
        stage.written();

        // They stay for the next episode, whatever the settings say.
        stage.command(PlayerCommand::Next).await;
        {
            let port = stage.port();
            assert_eq!((port.loads[1].volume, port.loads[1].speed), (55, 1.5));
        }
        stage.command(PlayerCommand::Stop).await;
        let written = stage.written();
        assert!(written.contains(&"volume 55".into()));
        assert_eq!(written.contains(&"speed 1.5".into()), remember);
    }
}

#[tokio::test(start_paused = true)]
async fn a_volume_or_speed_set_in_the_settings_during_play_is_left_alone() {
    let stage = Stage::new();
    stage.settings().remember_speed = true;
    stage.play(request("1")).await;
    {
        let mut settings = stage.settings();
        settings.volume = 80;
        settings.speed = 1.25;
    }
    stage.written();

    stage.command(PlayerCommand::Stop).await;
    let written = stage.written();
    let wrote = |what: &str| written.iter().any(|line| line.starts_with(what));
    assert!(!wrote("volume") && !wrote("speed"), "{written:?}");
}

#[tokio::test(start_paused = true)]
async fn a_setting_changed_during_play_stays_also_where_the_player_was_changed_too() {
    let stage = Stage::new();
    stage.settings().remember_speed = true;
    stage.play(request("1")).await;
    stage.event(PortEvent::Volume(50)).await;
    stage.event(PortEvent::Speed(1.5)).await;
    {
        let mut settings = stage.settings();
        settings.volume = 80;
        settings.speed = 1.25;
    }
    stage.written();

    stage.command(PlayerCommand::Stop).await;
    let written = stage.written();
    let wrote = |what: &str| written.iter().any(|line| line.starts_with(what));
    assert!(!wrote("volume") && !wrote("speed"), "{written:?}");
}

// Watched

#[tokio::test(start_paused = true)]
async fn the_threshold_marks_an_episode_once() {
    let mut stage = Stage::new();
    stage.settings().watched_threshold = 60;
    stage.play(request("1")).await;
    stage.told();
    stage.event(PortEvent::Position(59.9)).await;
    assert_eq!(stage.written(), NOTHING);

    stage.event(PortEvent::Position(60.0)).await;
    assert_eq!(stage.written(), ["7 ep 1 watched"]);
    assert_eq!(stage.library_changes(), 1);

    // Going back takes nothing away, and coming again adds nothing.
    stage.event(PortEvent::Seeked(5.0)).await;
    stage.event(PortEvent::Position(61.0)).await;
    assert_eq!(stage.written(), ["7 ep 1 at 5"]);
}

#[tokio::test(start_paused = true)]
async fn next_marks_an_episode_after_its_middle() {
    for (position, marks) in [(50.0, false), (51.0, true)] {
        let stage = Stage::new();
        stage.play(request("1")).await;
        stage.event(PortEvent::Position(position)).await;
        stage.command(PlayerCommand::Next).await;

        assert_eq!(stage.now().episode, episode("2"));
        let written = stage.written();
        assert_eq!(written.contains(&"7 ep 1 watched".into()), marks);
        assert!(!written.iter().any(|line| line.contains("ep 2")));
    }
}

#[tokio::test(start_paused = true)]
async fn the_end_of_the_file_ends_the_episode_where_it_ends() {
    let stage = Stage::new();
    stage.settings().auto_next = false;
    stage.play(request("1")).await;
    // The last position a player tells is a little older than the end.
    stage.event(PortEvent::Position(98.0)).await;
    stage.event(PortEvent::EndOfFile).await;

    assert_eq!(
        stage.written(),
        ["7 ep 1 watched", "7 ep 1 at 100", "7 ep 1 sat 0 s in mpv"]
    );
    let now = stage.now();
    assert_eq!((now.state, now.duration), (PlayerState::Idle, Some(100.0)));
}

/// Players report a stream that broke off as the end of the file.
#[tokio::test(start_paused = true)]
async fn an_end_in_the_middle_is_a_stream_that_broke_off() {
    for knows_the_length in [true, false] {
        let stage = Stage::new();
        stage.player.play(request("1"));
        stage.settle().await;
        if knows_the_length {
            stage.event(PortEvent::Duration(100.0)).await;
        }
        stage.event(PortEvent::Loaded).await;
        stage.event(PortEvent::Position(60.0)).await;
        stage.event(PortEvent::EndOfFile).await;

        assert_eq!(stage.state(), PlayerState::Loading);
        assert_eq!(stage.port().loads.len(), 2);
        assert_eq!(stage.port().loads[1].start, 60.0);
        stage.loaded().await;
        stage.event(PortEvent::EndOfFile).await;

        assert_eq!(stage.error().as_deref(), Some("player.stream_failed"));
        assert_eq!(stage.now().episode, episode("1"));
        let written = stage.written();
        assert!(!written.iter().any(|line| line.contains("watched")));
        assert!(written.contains(&"7 ep 1 at 60".into()));
    }
}

/// What a Retry asks for, so that it repeats the request and loses no place.
#[tokio::test(start_paused = true)]
async fn the_snapshot_says_where_the_episode_would_start_again() {
    // Not yet applied: the links never came.
    for asked in [StartAt::Beginning, StartAt::Resume, StartAt::Seconds(642.0)] {
        let stage = Stage::new();
        let failure = EngineError::Network {
            detail: "offline".into(),
        };
        stage.engine().failures.push_back(failure);
        stage.player.play(starting_at(asked));
        stage.settle().await;
        assert_eq!(stage.state(), PlayerState::Error);
        assert_eq!(stage.now().start, asked);
    }

    // Applied: where the episode got to, also past what counts as watched.
    let stage = Stage::new();
    stage.play(request("2")).await;
    stage.pass(1.0).await;
    stage.event(PortEvent::Position(95.0)).await;
    assert_eq!(stage.now().start, StartAt::Seconds(95.0));
}

#[tokio::test(start_paused = true)]
async fn the_snapshot_says_which_quality_the_session_wants() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    assert_eq!(stage.now().quality_wanted, QualityPref::Best);

    stage
        .command(PlayerCommand::SetQuality(QualityPref::Height(480)))
        .await;
    stage.loaded().await;
    stage.command(PlayerCommand::Next).await;

    assert_eq!(stage.now().quality_wanted, QualityPref::Height(480));
}

// The next episode

#[tokio::test(start_paused = true)]
async fn the_next_episode_starts_when_the_countdown_ends() {
    let mut stage = Stage::new();
    stage.settings().auto_next_seconds = 7;
    stage.play(request("2")).await;
    let id = stage.now().session_id;
    stage.told();
    stage.ends().await;

    assert_eq!(stage.state(), PlayerState::Ended);
    let offer = NextOffer {
        episode: episode("2.5"),
        seconds: 7,
    };
    assert!(
        stage
            .told()
            .contains(&PlayerEvent::NextOffer(offer.clone()))
    );
    let shown = format!("{:?}", PortCommand::Countdown(Some(offer)));
    assert_eq!(stage.asked(), [shown]);

    stage.pass(6.9).await;
    assert_eq!(stage.state(), PlayerState::Ended);
    stage.pass(0.2).await;
    let now = stage.now();
    assert_eq!(
        (now.state, now.episode),
        (PlayerState::Loading, episode("2.5"))
    );
    assert_eq!((now.session_id, now.position), (id, 0.0));
    assert_eq!(stage.asked(), ["Countdown(None)", "Unload"]);
    assert_eq!(stage.port().loads.len(), 2);
    stage.loaded().await;
    // The list is asked for once.
    assert_eq!(stage.engine().lists, 1);
}

/// Only what the user starts lets a new engine pack be tested.
#[tokio::test(start_paused = true)]
async fn the_engine_hears_who_started_an_episode() {
    use StartedBy::{Moonreel, User};
    let after = async |seconds, command: Option<PlayerCommand>, event: Option<PortEvent>| {
        let stage = Stage::new();
        stage.settings().auto_next_seconds = seconds;
        stage.play(request("2")).await;
        if let Some(event) = event {
            stage.event(event).await;
        } else {
            stage.ends().await;
        }
        if let Some(command) = command {
            stage.command(command).await;
        }
        stage.pass(20.0).await;
        stage.engine().started_by.clone()
    };

    assert_eq!(after(7, None, None).await, [User, Moonreel]);
    assert_eq!(after(0, None, None).await[..2], [User, Moonreel]);
    let next = Some(PlayerCommand::Next);
    assert_eq!(after(7, next, None).await, [User, User]);
    let pressed = Some(PortEvent::NextPressed);
    assert_eq!(after(7, None, pressed).await, [User, User]);
    let failed = Some(PortEvent::Failed("network".into()));
    assert_eq!(after(7, None, failed).await, [User, Moonreel]);
}

/// A reloaded page hears no offer: it reads it, with the time that is left.
#[tokio::test(start_paused = true)]
async fn the_snapshot_holds_the_countdown_while_it_runs() {
    let stage = Stage::new();
    stage.settings().auto_next_seconds = 7;
    stage.play(request("2")).await;
    assert_eq!(stage.player.snapshot().unwrap().next_offer, None);

    stage.ends().await;
    stage.pass(3.0).await;

    let offer = NextOffer {
        episode: episode("2.5"),
        seconds: 4,
    };
    assert_eq!(stage.player.snapshot().unwrap().next_offer, Some(offer));
    stage.command(PlayerCommand::CancelAutoNext).await;
    assert_eq!(stage.player.snapshot().unwrap().next_offer, None);
}

#[tokio::test(start_paused = true)]
async fn a_countdown_can_be_cancelled_or_cut_short() {
    let rows = [
        (Some(PlayerCommand::CancelAutoNext), None),
        (Some(PlayerCommand::Stop), None),
        (None, Some(PortEvent::CancelNextPressed)),
        (None, Some(PortEvent::Closed)),
        (Some(PlayerCommand::Next), None),
        (None, Some(PortEvent::NextPressed)),
        (Some(PlayerCommand::Replay), None),
        (Some(PlayerCommand::Previous), None),
    ];
    let expected = [
        (PlayerState::Idle, "2"),
        (PlayerState::Idle, "2"),
        (PlayerState::Idle, "2"),
        (PlayerState::Idle, "2"),
        (PlayerState::Loading, "2.5"),
        (PlayerState::Loading, "2.5"),
        (PlayerState::Loading, "2"),
        (PlayerState::Loading, "1"),
    ];
    for ((command, event), (state, number)) in rows.into_iter().zip(expected) {
        let stage = Stage::new();
        stage.play(request("2")).await;
        stage.ends().await;
        assert_eq!(stage.state(), PlayerState::Ended);
        if let Some(command) = command.clone() {
            stage.command(command).await;
        }
        if let Some(event) = event.clone() {
            stage.event(event).await;
        }
        stage.pass(20.0).await;
        let now = stage.now();
        let result = (now.state, &*now.episode.0);
        assert_eq!(result, (state, number), "{command:?} {event:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn without_a_countdown_the_next_episode_starts_at_once() {
    let mut stage = Stage::new();
    stage.settings().auto_next_seconds = 0;
    stage.play(request("1")).await;
    stage.told();
    stage.ends().await;
    let now = stage.now();
    assert_eq!(
        (now.state, now.episode),
        (PlayerState::Loading, episode("2"))
    );
    let told = stage.told();
    assert!(
        !told
            .iter()
            .any(|one| matches!(one, PlayerEvent::NextOffer(_)))
    );
}

#[tokio::test(start_paused = true)]
async fn the_session_ends_where_nothing_follows() {
    let off = |stage: &Stage| stage.settings().auto_next = false;
    let no_list = |stage: &Stage| stage.engine().episodes = Err(EngineError::NoEpisodes);
    let as_usual = |_: &Stage| ();
    let rows = [
        ("the last one", "3", as_usual as fn(&Stage)),
        ("auto-next is off", "1", off),
        ("no list", "1", no_list),
    ];
    for (name, number, prepare) in rows {
        let stage = Stage::new();
        prepare(&stage);
        stage.play(request(number)).await;
        stage.ends().await;
        assert_eq!(stage.state(), PlayerState::Idle, "{name}");
        assert_eq!(stage.asked(), ["stop"], "{name}");
        assert_eq!(stage.error(), None, "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_late_list_is_waited_for() {
    let stage = Stage::new();
    stage.engine().list_hangs.send_replace(true);
    stage.play(request("1")).await;
    stage.command(PlayerCommand::Next).await;
    assert_eq!(stage.now().episode, episode("1"));

    stage.ends().await;
    stage.pass(30.0).await;
    assert_eq!(stage.state(), PlayerState::Ended);

    stage.engine().list_hangs.send_replace(false);
    stage.settle().await;
    assert!(stage.now().has_next);
    stage.pass(10.0).await;
    assert_eq!(stage.now().episode, episode("2"));
}

#[tokio::test(start_paused = true)]
async fn any_episode_can_follow_also_while_one_resolves() {
    let stage = Stage::new();
    stage.engine().hangs.send_replace(true);
    stage.player.play(request("1"));
    stage.settle().await;
    stage
        .command(PlayerCommand::PlayEpisode(episode("3")))
        .await;
    assert_eq!(stage.engine().cancelled, 1);
    stage.engine().hangs.send_replace(false);
    stage.settle().await;
    stage.loaded().await;
    assert_eq!(stage.now().episode, episode("3"));
    assert_eq!(stage.engine().resolves, ["7 1 Sub", "7 3 Sub"]);
    assert_eq!(stage.port().loads.len(), 1);
}

// Commands

#[tokio::test(start_paused = true)]
async fn commands_reach_the_player_within_their_limits() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    let rows = [
        (PlayerCommand::Pause, "Pause(true)"),
        (PlayerCommand::Resume, "Pause(false)"),
        (PlayerCommand::TogglePause, "Pause(true)"),
        (PlayerCommand::SeekTo(12.5), "SeekTo(12.5)"),
        (PlayerCommand::SeekTo(500.0), "SeekTo(100.0)"),
        (PlayerCommand::SeekTo(-5.0), "SeekTo(0.0)"),
        (PlayerCommand::SeekBy(-10.0), "SeekBy(-10.0)"),
        (PlayerCommand::Replay, "SeekTo(0.0)"),
        (PlayerCommand::SetVolume(200), "Volume(100)"),
        (PlayerCommand::SetMuted(true), "Muted(true)"),
        (PlayerCommand::SetSpeed(9.0), "Speed(2.0)"),
        (
            PlayerCommand::SetSubtitlesVisible(false),
            "SubtitlesVisible(false)",
        ),
        (PlayerCommand::SetSubtitleDelay(-0.5), "SubtitleDelay(-0.5)"),
        (PlayerCommand::SetSubtitleScale(1.5), "SubtitleScale(1.5)"),
        (PlayerCommand::SetAudioDelay(0.25), "AudioDelay(0.25)"),
    ];
    for (command, expected) in rows {
        stage.command(command).await;
        assert_eq!(stage.asked(), [expected]);
    }
    stage.event(PortEvent::Paused(true)).await;
    stage.command(PlayerCommand::TogglePause).await;
    assert_eq!(stage.asked(), ["Pause(false)"]);
}

#[tokio::test(start_paused = true)]
async fn a_player_out_of_reach_plays_on_without_controls() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.event(PortEvent::ControlLost).await;
    let now = stage.now();
    assert_eq!(now.state, PlayerState::Playing);
    assert_eq!(now.capabilities, Capabilities::default());
    assert_eq!(stage.error().as_deref(), Some("player.ipc_lost"));
    stage.command(PlayerCommand::Pause).await;
    assert_eq!(stage.asked(), NOTHING);

    stage.event(PortEvent::Closed).await;
    assert_eq!((stage.state(), stage.error()), (PlayerState::Idle, None));
}

#[tokio::test(start_paused = true)]
async fn closing_the_player_ends_the_session() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.event(PortEvent::Position(33.0)).await;
    // The events end without a word, as when the player is killed.
    stage.port().events = None;
    stage.settle().await;
    assert_eq!((stage.state(), stage.error()), (PlayerState::Idle, None));
    assert_eq!(stage.written()[0], "7 ep 1 at 33");
}

// Quality

#[tokio::test(start_paused = true)]
async fn quality_changes_in_place_while_the_links_are_fresh() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    let id = stage.now().session_id;
    stage.event(PortEvent::Position(40.0)).await;
    stage.event(PortEvent::Paused(true)).await;
    stage.pass(9.0 * 60.0).await;

    stage
        .command(PlayerCommand::SetQuality(QualityPref::Height(720)))
        .await;
    assert_eq!(stage.engine().resolves.len(), 1);
    {
        let port = stage.port();
        let media = &port.loads[1];
        assert_eq!(media.url, "https://example.invalid/1/720p");
        assert_eq!((media.start, media.paused), (40.0, true));
    }
    let now = stage.now();
    assert_eq!((now.session_id, &*now.quality), (id, "720p"));
    stage.event(PortEvent::Loaded).await;
    assert_eq!(stage.state(), PlayerState::Paused);

    // Nothing better is there, so nothing is loaded again.
    stage
        .command(PlayerCommand::SetQuality(QualityPref::Height(720)))
        .await;
    assert_eq!(stage.port().loads.len(), 2);

    stage.pass(61.0).await;
    stage
        .command(PlayerCommand::SetQuality(QualityPref::Height(480)))
        .await;
    assert_eq!(stage.engine().resolves.len(), 2);
    let now = stage.now();
    assert_eq!((now.session_id, &*now.quality), (id, "1080p"));
    assert!(now.quality_fallback);
    {
        let port = stage.port();
        assert_eq!(port.loads[2].url, "https://example.invalid/2/1080p");
        assert_eq!(port.loads[2].start, 40.0);
    }
    // It is one sitting all the same.
    stage.event(PortEvent::Loaded).await;
    stage.written();
    stage.command(PlayerCommand::Stop).await;
    let sittings = stage.written();
    assert_eq!(sittings.iter().filter(|one| one.contains("sat")).count(), 1);
}

// Streams that die

#[tokio::test(start_paused = true)]
async fn a_stream_that_dies_is_resolved_again_once_in_two_minutes() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.event(PortEvent::Duration(3000.0)).await;
    stage.event(PortEvent::Position(40.0)).await;
    stage.written();

    stage.event(PortEvent::Failed("network".into())).await;
    assert_eq!(stage.written(), ["7 ep 1 at 40"]);
    assert_eq!(stage.port().loads[1].start, 40.0);
    assert_eq!(stage.port().loads[1].url, "https://example.invalid/2/1080p");
    stage.loaded().await;

    stage.event(PortEvent::Duration(3000.0)).await;
    stage.plays(120).await;
    stage.event(PortEvent::Failed("network".into())).await;
    assert_eq!(stage.port().loads.len(), 3);
    assert_eq!(stage.port().loads[2].start, 160.0);
    stage.loaded().await;

    stage.event(PortEvent::Duration(3000.0)).await;
    stage.plays(110).await;
    stage.event(PortEvent::Failed("network".into())).await;
    assert_eq!(stage.state(), PlayerState::Error);
    assert_eq!(stage.error().as_deref(), Some("player.stream_failed"));
    assert!(stage.now().error.unwrap().retryable);
    assert_eq!(stage.now().position, 270.0);
    assert_eq!(stage.port().loads.len(), 3);
    assert_eq!(stage.asked(), ["stop"]);
}

/// Each time the stream loads, and takes longer to fail than two minutes.
#[tokio::test(start_paused = true)]
async fn a_stream_that_loads_and_does_not_play_on_is_not_tried_for_ever() {
    let another_quality = PlayerCommand::SetQuality(QualityPref::Height(720));
    // Seconds that play, a jump of the user, another quality.
    let rows = [
        (0, None, None),
        (1, None, None),
        (1, Some(400.0), None),
        (0, None, Some(another_quality)),
    ];
    for (seconds, jump, command) in rows {
        let row = format!("{seconds} {jump:?} {command:?}");
        let stage = Stage::new();
        stage.play(request("1")).await;
        stage.event(PortEvent::Duration(3000.0)).await;
        stage.event(PortEvent::Position(40.0)).await;
        stage.event(PortEvent::EndOfFile).await;
        assert_eq!(stage.engine().resolves.len(), 2, "{row}");

        stage.loaded().await;
        stage.event(PortEvent::Duration(3000.0)).await;
        // Where it starts is no progress.
        stage.event(PortEvent::Position(40.0)).await;
        stage.plays(seconds).await;
        if let Some(to) = jump {
            stage.event(PortEvent::Position(to)).await;
            stage.event(PortEvent::Seeked(to)).await;
        }
        if let Some(command) = command {
            stage.command(command).await;
            stage.loaded().await;
            stage.event(PortEvent::Duration(3000.0)).await;
        }
        stage.event(PortEvent::Buffering(true)).await;
        stage.pass(150.0).await;
        stage.event(PortEvent::EndOfFile).await;

        let error = stage.error();
        assert_eq!(error.as_deref(), Some("player.stream_failed"), "{row}");
        assert_eq!(stage.engine().resolves.len(), 2, "{row}");
    }
}

/// The countdown leads to an episode that never plays, and not on through the whole list.
#[tokio::test(start_paused = true)]
async fn auto_next_stops_at_an_episode_that_does_not_play() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.ends().await;
    stage.pass(10.1).await;
    for _ in 0..2 {
        assert_eq!(stage.now().episode, episode("2"));
        stage.loaded().await;
        stage.event(PortEvent::Buffering(true)).await;
        stage.pass(150.0).await;
        stage.event(PortEvent::EndOfFile).await;
    }

    assert_eq!(stage.error().as_deref(), Some("player.stream_failed"));
    assert_eq!(stage.engine().resolves.len(), 3);
}

#[tokio::test(start_paused = true)]
async fn a_stream_that_never_loads_is_not_tried_for_ever() {
    for failure in [PortEvent::Failed("404".into()), PortEvent::EndOfFile] {
        let stage = Stage::new();
        stage.player.play(starting_at(StartAt::Seconds(45.0)));
        stage.settle().await;
        // Slower than the two minutes that part one failure from the next.
        stage.pass(150.0).await;
        stage.event(failure.clone()).await;
        assert_eq!(stage.state(), PlayerState::Loading);
        assert_eq!(stage.port().loads[1].start, 45.0);
        stage.pass(150.0).await;
        stage.event(failure).await;

        assert_eq!(stage.error().as_deref(), Some("player.load_failed"));
        assert_eq!(stage.engine().resolves.len(), 2);
        assert_eq!(stage.written(), NOTHING);
    }
}

#[tokio::test(start_paused = true)]
async fn another_episode_has_its_own_failures() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.event(PortEvent::Failed("network".into())).await;
    stage.loaded().await;
    stage.command(PlayerCommand::Next).await;
    stage.loaded().await;
    stage.event(PortEvent::Failed("network".into())).await;
    assert_eq!(stage.state(), PlayerState::Loading);
}

// Back ends

#[tokio::test(start_paused = true)]
async fn another_back_end_takes_over_and_keeps_the_session() {
    let mut stage = Stage::with(&[Backend::Vlc, Backend::Iina, Backend::Mpv]);
    stage.settings().default_backend = Backend::Mpv;
    stage.ports[2].state.lock().unwrap().does_not_start = true;
    stage.player.play(request("1"));
    stage.settle().await;

    assert_eq!(stage.now().backend, Backend::Iina);
    let text = |value: &str| ErrorParam::Text(value.into());
    let toast = Toast {
        code: "player.backend_start_failed".into(),
        params: BTreeMap::from([
            ("backend".into(), text("mpv")),
            ("used".into(), text("iina")),
        ]),
        level: ToastLevel::Warning,
    };
    assert_eq!(stage.told(), [PlayerEvent::Toast(toast)]);

    // The next load does not go through it all again.
    stage
        .command(PlayerCommand::PlayEpisode(episode("2")))
        .await;
    assert_eq!(stage.ports[1].state.lock().unwrap().loads.len(), 2);
    assert_eq!(stage.told(), []);
}

#[tokio::test(start_paused = true)]
async fn the_request_names_a_back_end_over_the_setting() {
    let stage = Stage::with(&[Backend::Mpv, Backend::Vlc]);
    let backend = Some(Backend::Vlc);
    stage.player.play(PlaybackRequest {
        backend,
        ..request("1")
    });
    stage.settle().await;
    assert_eq!(stage.now().backend, Backend::Vlc);
    assert_eq!(stage.port().loads.len(), 0);
}

#[tokio::test(start_paused = true)]
async fn without_any_player_the_session_says_so() {
    let stage = Stage::new();
    stage.port().does_not_start = true;
    stage.player.play(request("1"));
    stage.settle().await;
    assert_eq!(stage.error().as_deref(), Some("player.no_backend"));
}

/// With the Flatpak asked for, no other mpv is looked for: a package would change nothing.
#[tokio::test(start_paused = true)]
async fn a_flatpak_that_is_asked_for_and_not_there_comes_without_a_command() {
    let stage = Stage::new();
    stage.settings().mpv_flatpak = true;
    stage.port().does_not_start = true;
    stage.port().unavailable = Some(Unavailable::NotInstalled);
    stage.player.play(request("1"));
    stage.settle().await;

    let params = stage.now().error.unwrap().params;
    assert_eq!(params["reason"], ErrorParam::Text("flatpak_missing".into()));
    assert!(!params.contains_key("command"));
}

/// A command to install mpv helps only where there is none.
#[tokio::test(start_paused = true)]
async fn only_a_missing_player_comes_with_a_way_to_install_it() {
    let rows = [
        (Some(Unavailable::NotInstalled), "not_installed"),
        (Some(Unavailable::TooOld), "too_old"),
        (Some(Unavailable::NotSupportedOnOs), "not_supported"),
        (None, "not_started"),
    ];
    for (unavailable, reason) in rows {
        let stage = Stage::new();
        stage.port().does_not_start = true;
        stage.port().unavailable = unavailable;
        stage.player.play(request("1"));
        stage.settle().await;

        let params = stage.now().error.unwrap().params;
        assert_eq!(params["reason"], ErrorParam::Text(reason.into()));
        if unavailable != Some(Unavailable::NotInstalled) {
            assert!(!params.contains_key("command"), "{reason}");
        }
    }
}

// Shows without an AniList ID

#[tokio::test(start_paused = true)]
async fn the_first_resolve_names_an_unmatched_show() {
    let mut stage = Stage::new();
    stage.engine().names_the_show = Some(SHOW);
    stage.play(unmatched()).await;
    assert_eq!(stage.now().anilist_id, Some(SHOW));
    stage.command(PlayerCommand::Next).await;
    stage.loaded().await;

    // Its local ID is gone by now.
    assert_eq!(stage.engine().resolves, ["local 3 2 Sub", "7 2.5 Sub"]);
    assert_eq!(stage.written(), ["7 ep 2 at 0", "7 ep 2 sat 0 s in mpv"]);
    let told = stage.told();
    assert!(!told.iter().any(|one| matches!(one, PlayerEvent::Toast(_))));
}

#[tokio::test(start_paused = true)]
async fn a_show_that_stays_unknown_plays_and_leaves_no_trace() {
    let mut stage = Stage::new();
    stage.play(unmatched()).await;
    stage.event(PortEvent::Position(90.0)).await;
    stage.pass(6.0).await;
    stage.ends().await;
    stage.pass(11.0).await;
    stage.loaded().await;
    stage.command(PlayerCommand::Stop).await;

    assert_eq!(
        stage.engine().resolves,
        ["local 3 2 Sub", "local 3 2.5 Sub"]
    );
    assert_eq!(stage.now().anilist_id, None);
    assert_eq!(stage.written(), NOTHING);
    let told = stage.told();
    let toasts: Vec<_> = told
        .iter()
        .filter_map(|one| match one {
            PlayerEvent::Toast(toast) => Some(&*toast.code),
            _ => None,
        })
        .collect();
    assert_eq!(toasts, ["player.progress_not_saved"]);
    assert!(
        !told
            .iter()
            .any(|one| matches!(one, PlayerEvent::LibraryChanged(_)))
    );
}

#[tokio::test(start_paused = true)]
async fn the_page_keeps_the_show_it_asked_for() {
    // A source the user has chosen by hand can call itself something else.
    let stage = Stage::new();
    stage.engine().names_the_show = Some(AnilistId(99));
    stage.play(request("1")).await;
    assert_eq!(stage.now().anilist_id, Some(SHOW));
}

// What is left of the last file

#[tokio::test(start_paused = true)]
async fn a_player_that_was_about_to_start_is_stopped_with_its_episode() {
    let stage = Stage::new();
    stage.port().start_hangs = true;
    stage.player.play(request("1"));
    stage.settle().await;
    stage.engine().hangs.send_replace(true);

    stage
        .command(PlayerCommand::PlayEpisode(episode("3")))
        .await;

    assert_eq!(stage.state(), PlayerState::Resolving);
    assert_eq!(stage.asked(), ["stop"]);
}

#[tokio::test(start_paused = true)]
async fn late_news_of_the_last_file_is_not_about_the_next_one() {
    let stage = Stage::new();
    stage.player.play(request("1"));
    stage.settle().await;
    stage.engine().hangs.send_replace(true);

    // Told while the command is on its way.
    stage
        .player
        .command(PlayerCommand::PlayEpisode(episode("3")));
    for event in [
        PortEvent::Duration(100.0),
        PortEvent::Paused(true),
        PortEvent::Loaded,
        PortEvent::Position(90.0),
        PortEvent::NextPressed,
        PortEvent::Volume(30),
    ] {
        stage.event(event).await;
    }

    let now = stage.now();
    assert_eq!(now.state, PlayerState::Resolving);
    assert_eq!((now.episode, now.duration), (episode("3"), None));
    // The player itself is the same one.
    assert_eq!(now.volume, 30);
    assert_eq!(stage.written(), [""; 0]);

    stage.engine().hangs.send_replace(false);
    stage.settle().await;
    assert!(!stage.port().loads[1].paused);
    stage.event(PortEvent::Loaded).await;
    assert_eq!(stage.state(), PlayerState::Playing);
}

#[tokio::test(start_paused = true)]
async fn the_next_key_at_the_end_of_the_countdown_skips_nothing() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.ends().await;
    stage.engine().hangs.send_replace(true);
    let seconds = stage.settings().auto_next_seconds;
    stage.pass(f64::from(seconds)).await;
    assert_eq!(stage.now().episode, episode("2"));

    stage.event(PortEvent::NextPressed).await;

    assert_eq!(stage.now().episode, episode("2"));
}

#[tokio::test(start_paused = true)]
async fn a_player_closed_between_two_episodes_ends_the_session() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.engine().hangs.send_replace(true);
    stage.command(PlayerCommand::Next).await;

    stage.event(PortEvent::Closed).await;

    assert_eq!(stage.state(), PlayerState::Idle);
    assert_eq!(stage.engine().cancelled, 1);
}

// Another quality with links that are too old

/// Twelve minutes into an episode whose engine takes its time.
async fn asked_for_another_quality() -> Stage {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.pass(12.0 * 60.0).await;
    stage.event(PortEvent::Position(40.0)).await;
    stage.engine().hangs.send_replace(true);
    stage
        .command(PlayerCommand::SetQuality(QualityPref::Height(720)))
        .await;
    stage
}

#[tokio::test(start_paused = true)]
async fn an_episode_plays_on_until_the_new_links_are_there() {
    let stage = asked_for_another_quality().await;
    assert_eq!(stage.engine().resolves.len(), 2);
    assert_eq!(stage.state(), PlayerState::Playing);

    stage.event(PortEvent::Position(60.0)).await;
    stage.command(PlayerCommand::Pause).await;
    assert_eq!(stage.asked(), ["Pause(true)"]);
    stage.event(PortEvent::Paused(true)).await;
    stage.engine().hangs.send_replace(false);
    stage.settle().await;

    let port = stage.port();
    let media = &port.loads[1];
    assert_eq!(media.url, "https://example.invalid/2/720p");
    assert_eq!((media.start, media.paused), (60.0, true));
}

#[tokio::test(start_paused = true)]
async fn an_episode_plays_on_without_new_links() {
    let mut stage = asked_for_another_quality().await;
    stage.told();
    let failure = EngineError::NoValidSources;
    stage.engine().failures.push_back(failure);

    stage.engine().hangs.send_replace(false);
    stage.settle().await;

    assert_eq!(stage.state(), PlayerState::Playing);
    assert_eq!(stage.port().loads.len(), 1);
    let told = stage.told();
    assert!(
        matches!(&told[..], [PlayerEvent::Toast(toast)] if toast.code == "engine.no_valid_sources"),
        "{told:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn new_links_are_of_no_use_to_the_next_episode() {
    let stage = asked_for_another_quality().await;

    stage.command(PlayerCommand::Next).await;

    assert_eq!(stage.engine().cancelled, 1);
    stage.engine().hangs.send_replace(false);
    stage.settle().await;
    assert_eq!(stage.port().loads.len(), 2);
    assert_eq!(stage.now().episode, episode("2"));
    assert_eq!(stage.now().quality, "720p");
}

// What must not get lost

#[tokio::test(start_paused = true)]
async fn an_episode_the_user_goes_to_starts_where_it_was_left() {
    for (policy, start) in [
        (ResumePolicy::Ask, 50.0),
        (ResumePolicy::Always, 50.0),
        (ResumePolicy::Never, 0.0),
    ] {
        for command in [
            PlayerCommand::Previous,
            PlayerCommand::Next,
            PlayerCommand::PlayEpisode(episode("3")),
        ] {
            let stage = Stage::new();
            stage.settings().resume = policy;
            for number in ["1", "2.5", "3"] {
                let mut progress = stage.store.progress.lock().unwrap();
                progress.insert(number.into(), at(50.0, false));
            }
            stage.play(request("2")).await;

            stage.command(command.clone()).await;

            assert_eq!(stage.port().loads[1].start, start, "{policy:?} {command:?}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn next_marks_an_episode_whose_stream_is_replaced() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.event(PortEvent::Position(70.0)).await;
    stage.engine().hangs.send_replace(true);
    stage.event(PortEvent::Failed("gone".into())).await;

    stage.command(PlayerCommand::Next).await;

    assert!(stage.written().contains(&"7 ep 1 watched".into()));
}

#[tokio::test(start_paused = true)]
async fn a_mark_that_was_not_stored_is_tried_again() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    *stage.store.refuses_a_mark.lock().unwrap() = true;
    stage.event(PortEvent::Position(86.0)).await;
    assert_eq!(stage.written(), [""; 0]);

    stage.pass(11.0).await;

    let written = stage.written();
    let marks = written.iter().filter(|line| line.contains("watched"));
    assert_eq!(marks.count(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_mark_that_was_cleared_is_stored_again() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.event(PortEvent::Position(86.0)).await;
    assert_eq!(stage.written(), ["7 ep 1 watched"]);

    // Those of another show say nothing about this one.
    stage.player.marks_cleared(Some(AnilistId(1)));
    stage.pass(5.0).await;
    assert_eq!(stage.written(), ["7 ep 1 at 86"]);

    // Those of every show, then of this one alone.
    for show in [None, Some(SHOW)] {
        stage.player.marks_cleared(show);
        stage.pass(5.0).await;
        assert_eq!(stage.written(), ["7 ep 1 at 86", "7 ep 1 watched again"]);
    }

    // What another episode brings is a mark like any other.
    stage.play(request("2")).await;
    stage.event(PortEvent::Position(86.0)).await;
    assert!(stage.written().contains(&"7 ep 2 watched".into()));
}

#[tokio::test(start_paused = true)]
async fn a_mark_waits_for_the_id_of_the_show() {
    let stage = Stage::new();
    stage
        .play(PlaybackRequest {
            show: WantedShow::Local(LOCAL),
            ..request("1")
        })
        .await;
    stage.event(PortEvent::Position(86.0)).await;
    stage.engine().names_the_show = Some(SHOW);
    stage.event(PortEvent::Failed("gone".into())).await;
    stage.loaded().await;

    stage.pass(6.0).await;

    assert!(stage.written().contains(&"7 ep 1 watched".into()));
}

#[tokio::test(start_paused = true)]
async fn only_what_the_settings_take_is_kept_for_later() {
    let stage = Stage::new();
    stage.settings().volume = 40;
    stage.settings().remember_speed = true;
    stage.play(request("1")).await;
    stage.event(PortEvent::Volume(110)).await;
    stage.event(PortEvent::Speed(2.2)).await;

    stage.event(PortEvent::Closed).await;

    let written = stage.written();
    assert!(
        written.ends_with(&["volume 100".into(), "speed 2".into()]),
        "{written:?}"
    );
}

// A show that gets another ID

const RIGHT: AnilistId = AnilistId(9);

#[tokio::test(start_paused = true)]
async fn a_running_session_goes_on_under_the_new_id() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.event(PortEvent::Position(20.0)).await;
    stage.pass(5.0).await;
    assert!(stage.written().contains(&"7 ep 1 at 20".into()));

    let from = WantedShow::Anilist(SHOW);
    let title = Some("The right one".into());
    stage.player.moved(from, RIGHT, title).await;
    assert_eq!(stage.now().anilist_id, Some(RIGHT));
    assert_eq!(stage.now().title, "The right one");
    stage.written();

    stage.event(PortEvent::Position(86.0)).await;
    stage.pass(5.0).await;
    stage.command(PlayerCommand::Stop).await;
    let written = stage.written();
    assert!(written.contains(&"9 ep 1 watched".into()), "{written:?}");
    assert!(
        written.iter().any(|line| line.starts_with("9 ep 1 sat")),
        "{written:?}"
    );
    assert!(written.iter().all(|line| line.starts_with("9 ")));
}

#[tokio::test(start_paused = true)]
async fn an_episode_whose_show_is_corrected_resumes_where_the_right_one_was_left() {
    let stage = Stage::new();
    stage
        .store
        .progress
        .lock()
        .unwrap()
        .insert("9 ep 2".into(), at(50.0, false));
    stage.engine().hangs.send_replace(true);
    stage.player.play(starting_at(StartAt::Resume));
    stage.settle().await;

    // From within the resolve, as the engine does it.
    let from = WantedShow::Anilist(SHOW);
    stage.player.moved(from, RIGHT, None).await;
    stage.engine().names_the_show = Some(RIGHT);
    stage.engine().hangs.send_replace(false);
    stage.settle().await;

    let now = stage.now();
    assert_eq!((now.anilist_id, now.position), (Some(RIGHT), 50.0));
}

#[tokio::test(start_paused = true)]
async fn a_show_without_an_id_is_saved_once_the_user_gives_it_one() {
    let stage = Stage::new();
    stage.play(unmatched()).await;
    stage.event(PortEvent::Position(20.0)).await;
    stage.pass(6.0).await;
    assert_eq!(stage.written(), NOTHING);

    let from = WantedShow::Local(LOCAL);
    stage.player.moved(from, RIGHT, None).await;
    stage.pass(6.0).await;
    assert!(stage.written().contains(&"9 ep 2 at 20".into()));
}

#[tokio::test(start_paused = true)]
async fn another_show_and_a_closed_player_are_left_alone() {
    let stage = Stage::new();
    let from = WantedShow::Anilist(AnilistId(1));
    stage.player.moved(from, RIGHT, None).await;
    stage.play(request("1")).await;
    stage.player.moved(from, RIGHT, None).await;
    assert_eq!(stage.now().anilist_id, Some(SHOW));

    stage.player.close().await;
    let from = WantedShow::Anilist(SHOW);
    stage.player.moved(from, RIGHT, None).await;
}

// Skip segments

fn skippable(kind: SegmentKind, start: f64, end: f64) -> SkipSegment {
    SkipSegment { kind, start, end }
}

/// The jumps that the player was asked for, since the last call.
fn jumps_asked(stage: &Stage) -> Vec<String> {
    let asked = stage.asked();
    let is_a_jump = |line: &String| line.starts_with("SeekTo");
    asked.into_iter().filter(is_a_jump).collect()
}

/// Episode 2 plays, with these times known.
async fn playing_with(segments: &[moonreel_storage::StoredSegment]) -> Stage {
    let stage = Stage::new();
    stage.knows("2", segments);
    stage.play(request("2")).await;
    stage
}

fn skips_intros_by_itself(stage: &Stage) {
    stage.settings().auto_skip_intro = true;
}

#[tokio::test(start_paused = true)]
async fn times_are_asked_for_at_the_start_and_once_with_the_length() {
    let stage = playing_with(&[]).await;
    stage.event(PortEvent::Duration(100.0)).await;
    stage.plays(3).await;

    assert_eq!(stage.extras().asked, ["7 2", "7 2 of 100"]);
}

#[tokio::test(start_paused = true)]
async fn a_segment_is_offered_while_playing_is_inside_it() {
    let mut stage = playing_with(&[segment(SegmentKind::Op, 10.0, 30.0)]).await;
    let intro = skippable(SegmentKind::Op, 10.0, 30.0);
    assert_eq!(stage.now().segments, [intro]);
    assert_eq!(stage.now().skip_offer, None);
    assert!(
        stage
            .asked()
            .contains(&format!("{:?}", PortCommand::Chapters(vec![intro])))
    );
    stage.told();

    stage.event(PortEvent::Position(10.0)).await;

    assert_eq!(stage.now().skip_offer, Some(intro));
    assert!(stage.told().contains(&PlayerEvent::SkipOffer(intro)));
    assert_eq!(stage.asked(), ["SkipOffer(Some(Op))"]);

    stage.event(PortEvent::Position(29.5)).await;

    assert_eq!(stage.now().skip_offer, None);
    assert_eq!(stage.asked(), ["SkipOffer(None)"]);
}

#[tokio::test(start_paused = true)]
async fn an_offer_is_taken_from_the_page_and_from_the_player() {
    let stage = playing_with(&[segment(SegmentKind::Op, 10.0, 30.0)]).await;
    stage.asked();
    // Outside an offer neither does anything.
    stage.command(PlayerCommand::SkipSegment).await;
    stage.event(PortEvent::SkipPressed).await;
    assert_eq!(stage.asked(), NOTHING);

    stage.event(PortEvent::Position(12.0)).await;
    stage.command(PlayerCommand::SkipSegment).await;

    assert_eq!(stage.now().skip_offer, None);
    assert_eq!(jumps_asked(&stage), ["SeekTo(30.0)"]);

    // The user goes back to watch it after all, and skips with the key.
    stage.jumps(30.0).await;
    stage.jumps(11.0).await;
    stage.event(PortEvent::SkipPressed).await;

    assert_eq!(jumps_asked(&stage), ["SeekTo(30.0)"]);
}

#[tokio::test(start_paused = true)]
async fn an_outro_that_reaches_the_end_ends_the_episode() {
    let stage = playing_with(&[segment(SegmentKind::Ed, 60.0, 98.0)]).await;
    stage.event(PortEvent::Position(61.0)).await;
    stage.written();
    stage.asked();

    stage.command(PlayerCommand::SkipSegment).await;

    let asked = stage.asked();
    assert!(asked.contains(&"Unload".to_owned()), "{asked:?}");
    assert!(!asked.iter().any(|line| line.starts_with("SeekTo")));
    assert!(stage.written().contains(&"7 ep 2 watched".to_owned()));
    let next = stage.now().next_offer.unwrap();
    assert_eq!(next.episode, episode("2.5"));
}

#[tokio::test(start_paused = true)]
async fn an_outro_that_begins_late_marks_the_episode() {
    let stage = playing_with(&[segment(SegmentKind::Ed, 75.0, 90.0)]).await;
    stage.written();

    stage.event(PortEvent::Position(74.0)).await;
    assert_eq!(stage.written(), NOTHING);
    stage.event(PortEvent::Position(75.5)).await;

    assert!(stage.written().contains(&"7 ep 2 watched".to_owned()));
}

#[tokio::test(start_paused = true)]
async fn a_segment_is_skipped_by_itself_once() {
    let stage = Stage::new();
    skips_intros_by_itself(&stage);
    stage.knows("2", &[segment(SegmentKind::Op, 10.0, 30.0)]);
    stage.play(request("2")).await;
    stage.asked();

    stage.event(PortEvent::Position(10.0)).await;

    assert_eq!(jumps_asked(&stage), ["SeekTo(30.0)"]);
    assert_eq!(stage.now().skip_offer, None);
    stage.jumps(30.0).await;

    // Going back to watch it is possible, also by playing into it again.
    stage.jumps(5.0).await;
    stage.event(PortEvent::Position(11.0)).await;

    assert_eq!(jumps_asked(&stage), NOTHING);
    assert!(stage.now().skip_offer.is_some());
}

#[tokio::test(start_paused = true)]
async fn a_jump_of_the_user_into_a_segment_only_offers_it() {
    let stage = Stage::new();
    skips_intros_by_itself(&stage);
    stage.knows("2", &[segment(SegmentKind::Op, 10.0, 30.0)]);
    stage.play(request("2")).await;
    stage.asked();

    stage.jumps(15.0).await;
    stage.event(PortEvent::Position(16.0)).await;

    assert_eq!(jumps_asked(&stage), NOTHING);
    assert!(stage.now().skip_offer.is_some());
}

#[tokio::test(start_paused = true)]
async fn a_segment_inside_another_is_skipped_by_itself() {
    let stage = Stage::new();
    skips_intros_by_itself(&stage);
    let segments = [
        segment(SegmentKind::Recap, 10.0, 60.0),
        segment(SegmentKind::Op, 30.0, 50.0),
    ];
    stage.knows("2", &segments);
    stage.play(request("2")).await;
    stage.asked();

    stage.event(PortEvent::Position(31.0)).await;

    assert_eq!(jumps_asked(&stage), ["SeekTo(50.0)"]);
}

#[tokio::test(start_paused = true)]
async fn a_jump_under_way_is_not_cut_short_by_a_segment_inside_it() {
    let stage = Stage::new();
    {
        let mut settings = stage.settings();
        settings.auto_skip_intro = true;
        settings.auto_skip_recap = true;
    }
    let segments = [
        segment(SegmentKind::Recap, 10.0, 60.0),
        segment(SegmentKind::Op, 20.0, 40.0),
    ];
    stage.knows("2", &segments);
    stage.play(request("2")).await;
    stage.asked();
    stage.event(PortEvent::Position(25.0)).await;
    assert_eq!(jumps_asked(&stage), ["SeekTo(60.0)"]);

    // The player has not begun to jump yet.
    stage.event(PortEvent::Position(25.5)).await;

    assert_eq!(jumps_asked(&stage), NOTHING);
}

/// Episode 2 plays with automatic intro skipping, and the times of 10 to 30 have not come.
async fn playing_while_the_times_are_asked_for() -> Stage {
    let stage = Stage::new();
    skips_intros_by_itself(&stage);
    stage.knows("2", &[segment(SegmentKind::Op, 10.0, 30.0)]);
    stage.extras().hangs.send_replace(true);
    stage.play(request("2")).await;
    stage.asked();
    stage
}

async fn times_come(stage: &Stage) {
    stage.extras().hangs.send_replace(false);
    stage.settle().await;
}

#[tokio::test(start_paused = true)]
async fn a_jump_made_before_the_times_came_only_offers_the_segment() {
    let stage = playing_while_the_times_are_asked_for().await;
    stage.jumps(15.0).await;
    // Playing goes on past where the jump landed.
    stage.event(PortEvent::Position(19.0)).await;

    times_come(&stage).await;

    assert_eq!(jumps_asked(&stage), NOTHING);
    assert!(stage.now().skip_offer.is_some());
}

#[tokio::test(start_paused = true)]
async fn only_the_last_jump_before_the_times_came_counts() {
    // Into the segment and out again, or only to before it: playing has entered it.
    for jumps in [&[15.0, 5.0][..], &[5.0]] {
        let stage = playing_while_the_times_are_asked_for().await;
        for to in jumps {
            stage.jumps(*to).await;
        }
        stage.event(PortEvent::Position(12.0)).await;

        times_come(&stage).await;

        assert_eq!(jumps_asked(&stage), ["SeekTo(30.0)"], "{jumps:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_jump_made_before_the_length_was_known_only_offers_the_segment() {
    let stage = Stage::new();
    skips_intros_by_itself(&stage);
    stage.knows("2", &[segment(SegmentKind::Op, 10.0, 30.0)]);
    stage.player.play(request("2"));
    stage.settle().await;
    stage.event(PortEvent::Loaded).await;
    stage.jumps(15.0).await;
    stage.asked();

    stage.event(PortEvent::Duration(100.0)).await;

    assert_eq!(jumps_asked(&stage), NOTHING);
    assert!(stage.now().skip_offer.is_some());
}

#[tokio::test(start_paused = true)]
async fn segments_that_touch_are_skipped_one_after_the_other() {
    let stage = Stage::new();
    {
        let mut settings = stage.settings();
        settings.auto_skip_intro = true;
        settings.auto_skip_recap = true;
    }
    stage.knows(
        "2",
        &[
            segment(SegmentKind::Recap, 10.0, 20.0),
            segment(SegmentKind::Op, 20.0, 40.0),
        ],
    );
    stage.play(request("2")).await;
    stage.asked();

    stage.event(PortEvent::Position(10.0)).await;
    assert_eq!(jumps_asked(&stage), ["SeekTo(20.0)"]);
    stage.jumps(20.0).await;

    assert_eq!(jumps_asked(&stage), ["SeekTo(40.0)"]);
}

#[tokio::test(start_paused = true)]
async fn a_resume_inside_a_segment_follows_the_setting() {
    for by_itself in [false, true] {
        let stage = Stage::new();
        stage.settings().auto_skip_intro = by_itself;
        stage.knows("2", &[segment(SegmentKind::Op, 10.0, 30.0)]);
        stage.play(starting_at(StartAt::Seconds(15.0))).await;

        stage.event(PortEvent::Position(15.0)).await;

        let jumps = jumps_asked(&stage);
        if by_itself {
            assert_eq!(jumps, ["SeekTo(30.0)"]);
        } else {
            assert_eq!(jumps, NOTHING);
            assert!(stage.now().skip_offer.is_some());
        }
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_is_offered_until_the_length_of_the_file_is_known() {
    let stage = Stage::new();
    stage.knows("2", &[segment(SegmentKind::Op, 10.0, 30.0)]);
    stage.player.play(request("2"));
    stage.settle().await;
    stage.event(PortEvent::Loaded).await;
    stage.event(PortEvent::Position(12.0)).await;
    assert_eq!(stage.now().segments, []);
    assert_eq!(stage.now().skip_offer, None);

    stage.event(PortEvent::Duration(100.0)).await;

    assert!(stage.now().skip_offer.is_some());
}

#[tokio::test(start_paused = true)]
async fn playing_never_waits_for_the_times() {
    let stage = Stage::new();
    stage.extras().hangs.send_replace(true);
    stage.knows("2", &[segment(SegmentKind::Op, 0.0, 30.0)]);
    stage.play(request("2")).await;
    stage.plays(3).await;
    assert_eq!(stage.state(), PlayerState::Playing);
    assert_eq!(stage.now().segments, []);

    stage.extras().hangs.send_replace(false);
    stage.settle().await;

    assert!(stage.now().skip_offer.is_some());
}

#[tokio::test(start_paused = true)]
async fn times_of_the_episode_before_do_not_reach_the_next() {
    let stage = Stage::new();
    stage.extras().hangs.send_replace(true);
    stage.knows("2", &[segment(SegmentKind::Op, 0.0, 30.0)]);
    stage.play(request("2")).await;
    stage.command(PlayerCommand::Next).await;
    stage.loaded().await;

    stage.extras().hangs.send_replace(false);
    stage.settle().await;
    stage.event(PortEvent::Position(5.0)).await;

    assert_eq!(stage.now().episode, episode("2.5"));
    assert_eq!(stage.now().segments, []);
    assert_eq!(stage.now().skip_offer, None);
}

#[tokio::test(start_paused = true)]
async fn the_answer_with_the_length_wins_unless_it_is_empty() {
    for (second, start) in [
        (vec![segment(SegmentKind::Op, 40.0, 60.0)], 40.0),
        (vec![], 10.0),
    ] {
        let stage = Stage::new();
        stage.extras().measured.insert("2".into(), second);
        stage.knows("2", &[segment(SegmentKind::Op, 10.0, 30.0)]);

        stage.play(request("2")).await;

        let segments = stage.now().segments;
        assert_eq!(segments.len(), 1);
        assert!(
            (segments[0].start - start).abs() < f64::EPSILON,
            "{segments:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn another_quality_keeps_the_times_and_marks_them_again() {
    let stage = playing_with(&[segment(SegmentKind::Op, 10.0, 30.0)]).await;
    stage.asked();

    let quality = QualityPref::Height(720);
    stage.command(PlayerCommand::SetQuality(quality)).await;
    stage.loaded().await;

    let asked = stage.asked();
    let marked = |line: &&String| line.starts_with("Chapters");
    assert_eq!(asked.iter().filter(marked).count(), 1, "{asked:?}");
    assert_eq!(stage.extras().asked, ["7 2", "7 2 of 100"]);
}

#[tokio::test(start_paused = true)]
async fn with_skip_times_off_there_is_no_offer() {
    let stage = Stage::new();
    stage.settings().skip_times = false;
    stage.knows("2", &[segment(SegmentKind::Op, 0.0, 30.0)]);

    stage.play(request("2")).await;
    stage.event(PortEvent::Position(5.0)).await;

    assert_eq!(stage.now().segments, []);
    assert_eq!(stage.now().skip_offer, None);
}

#[tokio::test(start_paused = true)]
async fn an_offer_is_taken_back_before_its_file_is_left() {
    enum Left {
        By(PlayerCommand),
        Told(PortEvent),
    }
    let ways = [
        Left::By(PlayerCommand::Next),
        Left::By(PlayerCommand::Previous),
        Left::By(PlayerCommand::SetQuality(QualityPref::Height(720))),
        Left::Told(PortEvent::Failed("network".into())),
        Left::Told(PortEvent::EndOfFile),
    ];
    for (nth, way) in ways.into_iter().enumerate() {
        let stage = playing_with(&[segment(SegmentKind::Op, 10.0, 30.0)]).await;
        stage.event(PortEvent::Position(12.0)).await;
        stage.asked();

        match way {
            Left::By(command) => stage.command(command).await,
            Left::Told(event) => stage.event(event).await,
        }

        let asked = stage.asked();
        let taken = asked.iter().position(|line| line == "SkipOffer(None)");
        // Before whatever follows, which may have words of its own on the screen.
        assert_eq!(taken, Some(0), "way {nth}: {asked:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn stopping_a_frozen_player_during_an_offer_waits_only_for_the_stop() {
    let stage = playing_with(&[segment(SegmentKind::Op, 10.0, 30.0)]).await;
    stage.event(PortEvent::Position(12.0)).await;
    stage.asked();
    stage.port().hangs = true;

    stage.player.command(PlayerCommand::Stop);
    stage.pass(2.1).await;

    assert_eq!(stage.state(), PlayerState::Idle);
    assert_eq!(stage.asked(), ["stop"]);
}

#[tokio::test(start_paused = true)]
async fn a_question_for_times_that_fails_leaves_playing_alone() {
    let stage = Stage::new();
    stage.extras().breaks = true;
    stage.play(request("2")).await;

    stage.event(PortEvent::Position(5.0)).await;
    stage.asked();

    stage.command(PlayerCommand::Pause).await;

    assert_eq!(stage.asked(), ["Pause(true)"]);
}

// Media controls

#[tokio::test(start_paused = true)]
async fn the_system_shows_the_session_from_its_start_to_its_end() {
    let stage = Stage::new();
    stage.extras().poster = Some("poster".into());
    assert_eq!(stage.shown(), None);

    stage.play(request("2")).await;
    // A position that only moves is told once a second.
    stage.pass(1.0).await;
    stage.event(PortEvent::Position(12.0)).await;

    let shown = stage.shown().unwrap();
    assert_eq!((&*shown.title, shown.episode), ("Big Show", episode("2")));
    assert_eq!(shown.cover, Some("poster".into()));
    assert_eq!((shown.duration, shown.playing), (Some(100.0), true));
    assert!((shown.position - 12.0).abs() < f64::EPSILON);

    stage.event(PortEvent::Paused(true)).await;
    assert!(!stage.shown().unwrap().playing);

    stage.command(PlayerCommand::Stop).await;
    assert_eq!(stage.shown(), None);
}

#[tokio::test(start_paused = true)]
async fn media_keys_do_what_the_bar_does() {
    let stage = Stage::new();
    stage.play(request("2")).await;
    stage.asked();

    for key in [
        MediaKey::Pause,
        MediaKey::Play,
        MediaKey::Toggle,
        MediaKey::SeekTo(50.0),
        MediaKey::SeekBy(-5.0),
        MediaKey::SeekForward,
        MediaKey::Volume(30),
    ] {
        stage.press(key).await;
    }

    assert_eq!(
        stage.asked(),
        [
            "Pause(true)",
            "Pause(false)",
            "Pause(true)",
            "SeekTo(50.0)",
            "SeekBy(-5.0)",
            "SeekBy(5.0)",
            "Volume(30)",
        ]
    );

    stage.press(MediaKey::Next).await;
    assert_eq!(stage.now().episode, episode("2.5"));
    stage.loaded().await;
    stage.press(MediaKey::Previous).await;
    assert_eq!(stage.now().episode, episode("2"));
    stage.loaded().await;
    stage.press(MediaKey::Stop).await;
    assert_eq!(stage.state(), PlayerState::Idle);
}

#[tokio::test(start_paused = true)]
async fn a_recovered_stream_marks_the_segments_again() {
    let stage = playing_with(&[segment(SegmentKind::Op, 10.0, 30.0)]).await;
    stage.event(PortEvent::Position(12.0)).await;
    stage.asked();

    stage.event(PortEvent::Failed("network".into())).await;
    assert_eq!(stage.now().skip_offer, None);
    stage.loaded().await;
    stage.event(PortEvent::Position(12.0)).await;

    let asked = stage.asked();
    assert!(
        asked.iter().any(|line| line.starts_with("Chapters")),
        "{asked:?}"
    );
    assert!(stage.now().skip_offer.is_some());
}

#[tokio::test(start_paused = true)]
async fn a_show_under_another_id_is_asked_about_again() {
    let stage = playing_with(&[segment(SegmentKind::Op, 10.0, 30.0)]).await;
    let right = AnilistId(9);

    let from = WantedShow::Anilist(SHOW);
    stage.player.moved(from, right, None).await;
    stage.settle().await;

    let asked = stage.extras().asked.clone();
    assert!(
        asked.contains(&"9 2".to_owned()) || asked.contains(&"9 2 of 100".to_owned()),
        "{asked:?}"
    );
}
