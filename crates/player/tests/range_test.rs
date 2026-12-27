// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! A range of episodes: they play one after the other, and after the last one nothing does.

mod support;

use moonreel_common::error::ErrorParam;
use moonreel_common::toast::{Toast, ToastLevel};
use moonreel_engine::EngineError;
use moonreel_player::port::PortEvent;
use moonreel_player::{EpisodeRange, PlaybackRequest, PlayerCommand, PlayerEvent, PlayerState};
use support::{Stage, episode, request};

/// The list of the stage is 1, 2, 2.5 and 3.
fn range(from: &str, episodes: &[&str]) -> PlaybackRequest {
    PlaybackRequest {
        queue: episodes.iter().map(|number| episode(number)).collect(),
        ..request(from)
    }
}

fn bounds(first: &str, last: &str) -> Option<EpisodeRange> {
    Some(EpisodeRange {
        first: episode(first),
        last: episode(last),
    })
}

fn playing(stage: &Stage) -> String {
    stage.now().episode.0
}

fn toasts(stage: &mut Stage) -> Vec<Toast> {
    let told = stage.told().into_iter();
    told.filter_map(|event| match event {
        PlayerEvent::Toast(toast) => Some(toast),
        _ => None,
    })
    .collect()
}

/// The file ends, and the countdown to the next one runs out.
async fn goes_on(stage: &Stage) {
    stage.ends().await;
    assert_eq!(stage.state(), PlayerState::Ended);
    stage.pass(10.0).await;
    stage.loaded().await;
}

#[tokio::test(start_paused = true)]
async fn a_range_plays_in_order_also_with_auto_next_off_and_then_ends() {
    for auto_next in [true, false] {
        let stage = Stage::new();
        stage.settings().auto_next = auto_next;
        stage.play(range("1", &["1", "2", "2.5"])).await;
        assert_eq!(stage.now().range, bounds("1", "2.5"));

        goes_on(&stage).await;
        assert_eq!(playing(&stage), "2");
        goes_on(&stage).await;
        assert_eq!(playing(&stage), "2.5");
        stage.ends().await;

        // Episode 3 is there, and is not played.
        assert_eq!(stage.state(), PlayerState::Idle);
        assert_eq!(stage.port().loads.len(), 3);
    }
}

#[tokio::test(start_paused = true)]
async fn a_range_follows_its_own_episodes_and_needs_no_list() {
    let stage = Stage::new();
    stage.engine().list_hangs.send_replace(true);
    stage.settings().auto_next_seconds = 0;
    stage.play(range("1", &["1", "2.5"])).await;

    stage.ends().await;

    stage.loaded().await;
    assert_eq!(playing(&stage), "2.5");
    stage.ends().await;
    assert_eq!(stage.state(), PlayerState::Idle);
}

#[tokio::test(start_paused = true)]
async fn cancelling_the_countdown_and_stopping_end_a_range() {
    for command in [PlayerCommand::CancelAutoNext, PlayerCommand::Stop] {
        let stage = Stage::new();
        stage.play(range("1", &["1", "2"])).await;
        stage.ends().await;

        stage.command(command).await;

        assert_eq!(stage.state(), PlayerState::Idle);
        assert_eq!(stage.port().loads.len(), 1);
    }
}

#[tokio::test(start_paused = true)]
async fn moving_by_hand_inside_a_range_keeps_it_and_outside_drops_it() {
    let stage = Stage::new();
    stage.play(range("2", &["2", "2.5"])).await;

    for command in [PlayerCommand::Next, PlayerCommand::Previous] {
        stage.command(command).await;
        stage.loaded().await;
        assert_eq!(stage.now().range, bounds("2", "2.5"));
    }
    stage.ends().await;
    stage.command(PlayerCommand::Replay).await;
    stage.loaded().await;
    assert_eq!(stage.now().range, bounds("2", "2.5"));

    // Before its first one.
    stage.command(PlayerCommand::Previous).await;
    stage.loaded().await;
    assert_eq!((playing(&stage).as_str(), stage.now().range), ("1", None));
    // Auto-next goes by the list again.
    goes_on(&stage).await;
    assert_eq!(playing(&stage), "2");
    goes_on(&stage).await;
    assert_eq!(playing(&stage), "2.5");
    goes_on(&stage).await;
    assert_eq!(playing(&stage), "3");
}

#[tokio::test(start_paused = true)]
async fn a_range_without_the_episode_that_is_asked_for_is_none() {
    let stage = Stage::new();
    stage.play(range("1", &["2", "2.5"])).await;
    assert_eq!(stage.now().range, None);
    goes_on(&stage).await;
    assert_eq!(playing(&stage), "2");
}

#[tokio::test(start_paused = true)]
async fn a_failure_in_the_middle_ends_the_session_and_says_which_range_it_was() {
    let stage = Stage::new();
    stage.play(range("1", &["1", "2", "3"])).await;
    stage
        .engine()
        .failures
        .push_back(EngineError::NoValidSources);
    stage.ends().await;
    stage.pass(10.0).await;

    assert_eq!(stage.state(), PlayerState::Error);
    assert_eq!(
        (playing(&stage).as_str(), stage.now().range),
        ("2", bounds("1", "3"))
    );
}

#[tokio::test(start_paused = true)]
async fn a_player_that_cannot_be_controlled_ends_a_range_and_says_so_once() {
    let mut stage = Stage::new();
    stage.port().launches = true;
    stage.player.play(range("1", &["1", "2"]));
    stage.settle().await;

    assert_eq!(stage.now().range, None);
    let expected = Toast {
        code: "player.range_ended".into(),
        params: [("backend".into(), ErrorParam::Text("mpv".into()))].into(),
        level: ToastLevel::Warning,
    };
    assert_eq!(toasts(&mut stage), [expected]);
    stage.pass(2000.0).await;
    stage.event(PortEvent::Closed).await;
    assert_eq!(
        (stage.state(), stage.port().loads.len()),
        (PlayerState::Idle, 1)
    );

    // With nothing after this episode there is nothing to say.
    stage.player.play(range("2", &["1", "2"]));
    stage.settle().await;
    assert_eq!(toasts(&mut stage), []);
}
