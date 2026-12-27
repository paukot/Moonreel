// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! A player that is started and cannot be controlled: how long it ran says whether the episode
//! was watched, and where that does not, the user is asked.

mod support;

use moonreel_common::ids::QualityPref;
use moonreel_player::port::PortEvent;
use moonreel_player::{Capabilities, PlayerCommand, PlayerState, StartAt};
use moonreel_storage::settings::Backend;
use moonreel_storage::{EpisodeProgress, SegmentKind};
use support::{Stage, request, segment};

const NOTHING: [&str; 0] = [];

async fn launch(stage: &Stage, episode: &str) {
    stage.port().launches = true;
    stage.player.play(request(episode));
    stage.settle().await;
    assert_eq!(stage.state(), PlayerState::Playing);
}

/// A player of an episode that the catalog says runs a hundred seconds.
async fn launched() -> Stage {
    let stage = Stage::new();
    stage.extras().length = Some(100.0);
    launch(&stage, "1").await;
    stage
}

async fn closes_after(stage: &Stage, seconds: f64) {
    stage.pass(seconds).await;
    stage.event(PortEvent::Closed).await;
}

fn asks(stage: &Stage) -> bool {
    stage.now().asks_if_watched
}

#[tokio::test(start_paused = true)]
async fn nothing_is_offered_for_a_player_that_cannot_be_controlled() {
    let stage = launched().await;
    assert_eq!(stage.now().capabilities, Capabilities::default());
    assert!(!stage.now().outlives_the_window() && !stage.now().ends_with_the_app());
    assert_eq!(stage.shown(), None);
    assert_eq!(stage.asked(), NOTHING);

    for command in [
        PlayerCommand::Pause,
        PlayerCommand::SeekTo(5.0),
        PlayerCommand::SetVolume(5),
        PlayerCommand::Next,
        PlayerCommand::Replay,
        PlayerCommand::CancelAutoNext,
        PlayerCommand::AnswerWatched(true),
    ] {
        stage.command(command).await;
    }

    assert_eq!(stage.asked(), NOTHING);
    assert_eq!(stage.written(), NOTHING);
    assert_eq!(
        (stage.state(), &*stage.now().episode.0),
        (PlayerState::Playing, "1")
    );
    // Nothing goes on from it, so the list of episodes is not asked for.
    assert_eq!(stage.engine().lists, 0);
}

#[tokio::test(start_paused = true)]
async fn a_player_that_ran_long_enough_marks_the_episode_by_itself() {
    let stage = launched().await;
    closes_after(&stage, 70.0).await;

    assert_eq!(
        stage.written(),
        ["7 ep 1 watched", "7 ep 1 sat 70 s in mpv"]
    );
    assert_eq!(stage.state(), PlayerState::Idle);
    assert!(!asks(&stage));
}

#[tokio::test(start_paused = true)]
async fn one_that_ran_shorter_leaves_a_question_and_no_position() {
    let stage = launched().await;
    // What was saved of the episode before stays.
    stage.pass(12.0).await;
    closes_after(&stage, 1.0).await;

    assert_eq!(stage.state(), PlayerState::Ended);
    assert!(asks(&stage));
    assert_eq!(stage.written(), ["7 ep 1 sat 13 s in mpv"]);

    stage.command(PlayerCommand::AnswerWatched(true)).await;

    assert_eq!(stage.written(), ["7 ep 1 watched"]);
    assert_eq!(stage.state(), PlayerState::Idle);
}

#[tokio::test(start_paused = true)]
async fn no_answer_and_an_answer_of_no_mark_nothing() {
    let stage = launched().await;
    closes_after(&stage, 1.0).await;
    stage.pass(29.9).await;
    assert!(asks(&stage));
    stage.pass(0.1).await;
    assert_eq!(stage.state(), PlayerState::Idle);
    assert!(!asks(&stage));

    for command in [PlayerCommand::AnswerWatched(false), PlayerCommand::Stop] {
        launch(&stage, "1").await;
        closes_after(&stage, 1.0).await;
        stage.command(command).await;
        assert_eq!(stage.state(), PlayerState::Idle);
    }
    assert!(stage.written().iter().all(|line| !line.contains("watched")));
}

#[tokio::test(start_paused = true)]
async fn the_length_is_that_of_aniskip_then_of_anilist_then_24_minutes() {
    // AniSkip's times are of a file of a hundred seconds.
    let stage = Stage::new();
    stage.knows("1", &[segment(SegmentKind::Op, 1.0, 20.0)]);
    stage.extras().length = Some(1000.0);
    launch(&stage, "1").await;
    closes_after(&stage, 70.0).await;
    assert!(stage.written().contains(&"7 ep 1 watched".into()));

    let stage = Stage::new();
    launch(&stage, "1").await;
    closes_after(&stage, 1007.0).await;
    assert!(asks(&stage));
    launch(&stage, "2").await;
    closes_after(&stage, 1008.0).await;
    assert!(stage.written().contains(&"7 ep 2 watched".into()));
}

#[tokio::test(start_paused = true)]
async fn stop_ends_the_player_and_then_goes_by_the_time_it_ran() {
    let stage = launched().await;
    stage.pass(70.0).await;
    stage.command(PlayerCommand::Stop).await;

    assert_eq!(stage.asked()[0], "stop");
    assert_eq!(
        stage.written(),
        ["7 ep 1 watched", "7 ep 1 sat 70 s in mpv"]
    );
    assert_eq!(stage.state(), PlayerState::Idle);

    launch(&stage, "2").await;
    stage.command(PlayerCommand::Stop).await;
    assert!(asks(&stage));
    // The end of the stopped player comes late, and changes nothing.
    stage.event(PortEvent::Closed).await;
    assert!(asks(&stage));
    stage.command(PlayerCommand::Stop).await;
    assert_eq!(stage.state(), PlayerState::Idle);
    assert_eq!(stage.written(), ["7 ep 2 sat 0 s in mpv"]);
}

#[tokio::test(start_paused = true)]
async fn a_second_play_and_quitting_go_by_the_time_and_ask_nothing() {
    let stage = launched().await;
    stage.pass(70.0).await;
    launch(&stage, "2").await;

    assert_eq!(
        stage.written(),
        ["7 ep 1 watched", "7 ep 1 sat 70 s in mpv"]
    );
    // The player of the first one is ended.
    assert_eq!(stage.asked(), ["stop"]);

    stage.pass(1.0).await;
    stage.player.close().await;

    assert_eq!(stage.written(), ["7 ep 2 sat 1 s in mpv"]);
    // It stays open.
    assert_eq!(stage.asked(), ["quit"]);
    assert_eq!(stage.state(), PlayerState::Idle);
}

#[tokio::test(start_paused = true)]
async fn quitting_marks_what_ran_long_enough_and_leaves_the_player_open() {
    let stage = launched().await;
    stage.pass(70.0).await;

    stage.player.close().await;

    assert!(stage.written().contains(&"7 ep 1 watched".into()));
    assert_eq!(stage.asked(), ["quit"]);
}

#[tokio::test(start_paused = true)]
async fn quitting_while_it_is_still_starting_leaves_it_open_too() {
    let stage = Stage::new();
    stage.port().start_hangs = true;
    stage.player.play(request("1"));
    stage.settle().await;
    assert_eq!(stage.state(), PlayerState::Loading);

    stage.player.close().await;

    assert_eq!(stage.asked(), ["quit"]);
}

#[tokio::test(start_paused = true)]
async fn one_that_takes_over_from_a_paused_player_is_not_paused() {
    let stage = Stage::with(&[Backend::Mpv, Backend::Vlc]);
    stage.extras().length = Some(100.0);
    stage.play(request("1")).await;
    stage.event(PortEvent::Paused(true)).await;
    stage.ports[0].state.lock().unwrap().does_not_start = true;
    stage.ports[1].state.lock().unwrap().launches = true;

    let quality = PlayerCommand::SetQuality(QualityPref::Height(720));
    stage.command(quality).await;

    assert_eq!(stage.state(), PlayerState::Playing);
    stage.pass(70.0).await;
    let events = stage.ports[1].state.lock().unwrap().events.clone();
    events.unwrap().send(PortEvent::Closed).unwrap();
    stage.settle().await;
    assert!(stage.written().contains(&"7 ep 1 watched".into()));
}

#[tokio::test(start_paused = true)]
async fn a_saved_position_is_where_the_player_starts() {
    let stage = Stage::new();
    let saved = EpisodeProgress {
        seconds: 45.0,
        duration: Some(100.0),
        watched: false,
        watched_at: None,
    };
    stage
        .store
        .progress
        .lock()
        .unwrap()
        .insert("1".into(), saved);
    stage.port().launches = true;
    let mut request = request("1");
    request.start = StartAt::Resume;
    stage.player.play(request);
    stage.settle().await;

    assert_eq!(stage.port().loads[0].start, 45.0);
    assert_eq!(stage.port().loads[0].show, "Big Show");
    assert_eq!(stage.port().loads[0].episode, "1");
}
