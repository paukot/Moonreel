// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! What a viewer sets up around an episode: a queue, a sleep timer, and the way a show is played.

mod support;

use moonreel_common::ids::{AnilistId, Mode, WantedShow};
use moonreel_player::port::{PortCommand, PortEvent};
use moonreel_player::{
    Ending, PlaybackRequest, PlayerCommand, PlayerEvent, PlayerState, QueueItem, SleepTimer,
    TrackInfo,
};
use moonreel_storage::{ShowPlayback, TrackChoice};
use support::{SHOW, Stage, episode, request};

const OTHER: AnilistId = AnilistId(8);

fn of(show: AnilistId, number: &str) -> QueueItem {
    QueueItem {
        show: WantedShow::Anilist(show),
        title: if show == SHOW { "Big Show" } else { "Other" }.into(),
        episode: episode(number),
        mode: Mode::Sub,
        file_id: None,
    }
}

fn last(items: &[QueueItem]) -> PlayerCommand {
    PlayerCommand::QueueLast(items.to_vec())
}

fn next(items: &[QueueItem]) -> PlayerCommand {
    PlayerCommand::QueueNext(items.to_vec())
}

fn playing(stage: &Stage) -> String {
    let now = stage.now();
    format!("{} {}", now.anilist_id.unwrap().0, now.episode.0)
}

fn waiting(stage: &Stage) -> Vec<String> {
    let entries = stage.now().queue.into_iter();
    entries
        .map(|entry| {
            let id = entry.item.show.anilist_id().unwrap();
            format!("{} {}", id.0, entry.item.episode.0)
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

// The queue

#[tokio::test(start_paused = true)]
async fn the_queue_plays_in_order_and_then_the_show_goes_on() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.command(last(&[of(OTHER, "2")])).await;
    stage.command(last(&[of(SHOW, "2.5")])).await;
    stage.command(next(&[of(SHOW, "3"), of(OTHER, "1")])).await;
    assert_eq!(waiting(&stage), ["7 3", "8 1", "8 2", "7 2.5"]);

    for expected in ["7 3", "8 1", "8 2", "7 2.5", "7 3"] {
        goes_on(&stage).await;
        assert_eq!(playing(&stage), expected);
    }
    assert!(waiting(&stage).is_empty());
    assert_eq!(stage.now().title, "Big Show");
}

#[tokio::test(start_paused = true)]
async fn the_queue_plays_also_with_auto_next_off() {
    let stage = Stage::new();
    stage.settings().auto_next = false;
    stage.play(request("1")).await;
    stage.command(last(&[of(OTHER, "2")])).await;

    goes_on(&stage).await;
    assert_eq!(playing(&stage), "8 2");
    stage.ends().await;
    assert_eq!(stage.state(), PlayerState::Idle);
    assert_eq!(stage.now().ending, Some(Ending::Finished));
}

#[tokio::test(start_paused = true)]
async fn next_takes_the_head_of_the_queue_and_an_entry_can_be_played_removed_or_all_cleared() {
    let stage = Stage::new();
    stage.play(request("3")).await;
    assert!(!stage.now().has_next);
    let all = [
        of(OTHER, "1"),
        of(OTHER, "2"),
        of(OTHER, "3"),
        of(SHOW, "1"),
    ];
    stage.command(last(&all)).await;
    assert!(stage.now().has_next);

    stage.command(PlayerCommand::Next).await;
    stage.loaded().await;
    assert_eq!(playing(&stage), "8 1");

    let ids: Vec<_> = stage.now().queue.iter().map(|entry| entry.id).collect();
    stage.command(PlayerCommand::QueueRemove(ids[0])).await;
    assert_eq!(waiting(&stage), ["8 3", "7 1"]);
    stage.command(PlayerCommand::QueuePlay(ids[2])).await;
    stage.loaded().await;
    assert_eq!(playing(&stage), "7 1");
    assert_eq!(waiting(&stage), ["8 3"]);
    stage.command(PlayerCommand::QueueClear).await;
    assert!(waiting(&stage).is_empty());
}

/// There is one order: what "Play next" puts first comes before the rest of the range.
#[tokio::test(start_paused = true)]
async fn the_rest_of_a_range_waits_in_the_queue_once_something_is_added() {
    let stage = Stage::new();
    let range = ["1", "2", "2.5"].map(episode).to_vec();
    stage
        .play(PlaybackRequest {
            queue: range,
            ..request("1")
        })
        .await;
    stage.command(next(&[of(OTHER, "3")])).await;

    assert_eq!(waiting(&stage), ["8 3", "7 2", "7 2.5"]);
    assert_eq!(stage.now().range, None);
}

#[tokio::test(start_paused = true)]
async fn a_countdown_follows_what_is_put_before_it() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.ends().await;
    assert_eq!(stage.now().next_offer.unwrap().queued, None);
    stage.pass(4.0).await;

    stage.command(next(&[of(OTHER, "3")])).await;

    let offer = stage.now().next_offer.unwrap();
    assert_eq!(offer.queued, Some(of(OTHER, "3")));
    stage.pass(10.0).await;
    assert_eq!(playing(&stage), "8 3");
}

#[tokio::test(start_paused = true)]
async fn another_play_leaves_the_queue_and_the_timer_and_a_stop_ends_both() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.command(last(&[of(OTHER, "2")])).await;
    let timer = PlayerCommand::SetSleepTimer(Some(SleepTimer::Episode));
    stage.command(timer).await;

    stage.play(request("3")).await;
    assert_eq!(waiting(&stage), ["8 2"]);
    assert_eq!(stage.now().sleep, Some(SleepTimer::Episode));

    stage.command(PlayerCommand::Stop).await;
    assert_eq!(stage.now().ending, None);
    stage.play(request("1")).await;
    assert!(waiting(&stage).is_empty());
    assert_eq!(stage.now().sleep, None);
}

#[tokio::test(start_paused = true)]
async fn the_queue_has_a_limit_and_says_so() {
    let mut stage = Stage::new();
    stage.play(request("1")).await;
    stage.command(last(&vec![of(OTHER, "2"); 99])).await;
    stage.told();
    stage.command(last(&[of(OTHER, "1"), of(OTHER, "3")])).await;

    assert_eq!(stage.now().queue.len(), 100);
    assert_eq!(waiting(&stage).last().unwrap(), "8 1");
    let is_told = |event: &PlayerEvent| matches!(event, PlayerEvent::Toast(toast) if toast.code == "player.queue_full");
    assert!(stage.told().iter().any(is_told));
}

// The sleep timer

#[tokio::test(start_paused = true)]
async fn the_timer_ends_the_session_with_its_episode_whatever_waits() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.command(last(&[of(OTHER, "2")])).await;
    let timer = PlayerCommand::SetSleepTimer(Some(SleepTimer::Episode));
    stage.command(timer).await;

    stage.ends().await;

    let now = stage.now();
    assert_eq!(now.state, PlayerState::Idle);
    assert_eq!((now.ending, now.has_next), (Some(Ending::Finished), true));
}

#[tokio::test(start_paused = true)]
async fn the_timer_ends_the_session_in_so_many_minutes() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    let timer = PlayerCommand::SetSleepTimer(Some(SleepTimer::Minutes(2)));
    stage.command(timer).await;
    assert_eq!(stage.now().sleep, Some(SleepTimer::Minutes(2)));
    stage.plays(61).await;
    assert_eq!(stage.now().sleep, Some(SleepTimer::Minutes(1)));
    stage.written();
    stage.pass(60.0).await;

    let now = stage.now();
    assert_eq!(
        (now.state, now.ending, now.sleep),
        (PlayerState::Idle, Some(Ending::Asleep), None)
    );
    assert!(stage.written().contains(&"7 ep 1 at 61".to_string()));
}

#[tokio::test(start_paused = true)]
async fn a_timer_that_is_turned_off_ends_nothing() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    let timer = PlayerCommand::SetSleepTimer(Some(SleepTimer::Minutes(1)));
    stage.command(timer).await;
    stage.command(PlayerCommand::SetSleepTimer(None)).await;
    stage.pass(100.0).await;
    assert_eq!(stage.state(), PlayerState::Playing);
}

// How a show is played

fn track(id: i64, kind: &str, lang: Option<&str>, title: Option<&str>, on: bool) -> TrackInfo {
    TrackInfo {
        id,
        kind: kind.into(),
        title: title.map(Into::into),
        lang: lang.map(Into::into),
        codec: None,
        selected: on,
    }
}

async fn has_tracks(stage: &Stage, tracks: Vec<TrackInfo>) {
    stage.event(PortEvent::TracksChanged(tracks)).await;
}

fn choice(lang: &str, title: &str) -> TrackChoice {
    TrackChoice::Track {
        lang: Some(lang.into()),
        title: Some(title.into()),
    }
}

#[tokio::test(start_paused = true)]
async fn what_was_chosen_for_a_show_is_there_in_its_next_episode() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    let tracks = vec![
        track(1, "audio", Some("jpn"), None, true),
        track(2, "audio", Some("eng"), Some("Dub"), false),
        track(1, "sub", Some("eng"), Some("Full"), true),
        track(2, "sub", Some("eng"), Some("Signs"), false),
    ];
    has_tracks(&stage, tracks).await;
    for command in [
        PlayerCommand::SetAudioTrack(Some(2)),
        PlayerCommand::SetSubtitleTrack(Some(2)),
        PlayerCommand::SetSubtitleDelay(0.5),
    ] {
        stage.command(command).await;
    }
    stage.event(PortEvent::Speed(1.25)).await;
    let kept = ShowPlayback {
        audio: Some(choice("eng", "Dub")),
        subtitles: Some(choice("eng", "Signs")),
        subtitle_delay: Some(0.5),
        speed: Some(1.25),
    };
    assert_eq!(stage.store.playback.lock().unwrap()[&7], kept);

    // A session of its own, whose file has its tracks in another order.
    stage.command(PlayerCommand::Stop).await;
    stage.play(request("2")).await;
    let media = stage.port().loads.last().unwrap().clone();
    assert_eq!((media.speed, media.subtitle_delay), (1.25, 0.5));
    stage.asked();
    let tracks = vec![
        track(1, "audio", Some("eng"), Some("Dub"), false),
        track(2, "audio", Some("jpn"), None, true),
        track(3, "sub", Some("eng"), Some("Signs"), true),
        track(4, "sub", Some("eng"), Some("Full"), false),
    ];
    has_tracks(&stage, tracks.clone()).await;
    let audio = format!("{:?}", PortCommand::SetAudioTrack(Some(1)));
    // The subtitles are the right ones already.
    assert_eq!(stage.asked(), [audio]);
    // Once is enough: from here on the tracks are the user's to change.
    has_tracks(&stage, tracks).await;
    assert!(stage.asked().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_track_is_found_by_its_language_and_none_can_be_the_choice() {
    let stage = Stage::new();
    let kept = ShowPlayback {
        audio: Some(choice("eng", "Dub")),
        subtitles: Some(TrackChoice::Off),
        ..ShowPlayback::default()
    };
    stage.store.playback.lock().unwrap().insert(7, kept);
    stage.play(request("1")).await;
    stage.asked();
    let tracks = vec![
        track(1, "audio", Some("jpn"), None, true),
        track(2, "audio", Some("eng"), None, false),
        track(1, "sub", None, Some("Full"), true),
    ];
    has_tracks(&stage, tracks).await;
    let asked = [
        PortCommand::SetAudioTrack(Some(2)),
        PortCommand::SetSubtitleTrack(None),
    ];
    assert_eq!(stage.asked(), asked.map(|command| format!("{command:?}")));
}

#[tokio::test(start_paused = true)]
async fn a_show_from_the_queue_is_played_its_own_way() {
    let stage = Stage::new();
    stage.settings().remember_speed = true;
    let slow = ShowPlayback {
        speed: Some(0.75),
        ..ShowPlayback::default()
    };
    stage.store.playback.lock().unwrap().insert(8, slow);
    stage.play(request("1")).await;
    stage.event(PortEvent::Speed(1.5)).await;
    stage.command(PlayerCommand::SetSubtitleDelay(1.0)).await;
    stage.command(last(&[of(OTHER, "1")])).await;
    stage.written();

    stage.command(PlayerCommand::Next).await;
    let media = stage.port().loads.last().unwrap().clone();
    assert_eq!((media.speed, media.subtitle_delay), (0.75, 0.0));
    assert!(stage.written().contains(&"speed 1.5".to_string()));
    stage.loaded().await;
    // The speed of the one show is not that of all.
    stage.command(PlayerCommand::Stop).await;
    assert!(!stage.written().iter().any(|line| line.starts_with("speed")));
}

#[tokio::test(start_paused = true)]
async fn what_is_forgotten_while_the_show_plays_does_not_come_back() {
    let stage = Stage::new();
    stage.play(request("1")).await;
    stage.command(PlayerCommand::SetSubtitleDelay(1.0)).await;
    stage.store.playback.lock().unwrap().clear();
    stage.player.playback_forgotten(SHOW);
    stage.event(PortEvent::Speed(1.5)).await;

    let kept = ShowPlayback {
        speed: Some(1.5),
        ..ShowPlayback::default()
    };
    assert_eq!(stage.store.playback.lock().unwrap()[&7], kept);
}
