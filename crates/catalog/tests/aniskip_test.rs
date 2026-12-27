// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::mpsc::channel;
use std::time::Duration;

use moonreel_catalog::ShowInfo;
use moonreel_common::ids::{AnilistId, EpisodeNumber, MalId};
use moonreel_common::time::unix_now;
use moonreel_storage::{SegmentKind, StoredSegment};
use serde_json::{Value, json};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, ResponseTemplate};

use common::{World, titled};

const SHOW: AnilistId = AnilistId(7);
const MAL: MalId = MalId(1007);
const DAY: i64 = 24 * 3600;

fn episode(number: &str) -> EpisodeNumber {
    EpisodeNumber(number.into())
}

/// A world that knows the show.
async fn world() -> World {
    let world = World::new().await;
    let shows = json!({ "q0": { "media": [titled(SHOW.0, "Tou no Hi")] } });
    world.answers(shows).await;
    let found: Vec<ShowInfo> = world.catalog.search_metadata("tou").await.unwrap();
    assert_eq!(found[0].data.mal_id, Some(MAL));
    world
}

fn segment(kind: &str, start: f64, length: f64) -> Value {
    json!({
        "interval": { "startTime": start, "endTime": start + 90.0 },
        "skipType": kind,
        "skipId": "made-up",
        "episodeLength": length
    })
}

fn found(segments: &[Value]) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "found": true, "results": segments, "message": "made-up", "statusCode": 200
    }))
}

fn none() -> ResponseTemplate {
    ResponseTemplate::new(404).set_body_json(json!({
        "found": false, "results": [], "message": "made-up", "statusCode": 404
    }))
}

async fn answers(world: &World, length: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/v2/skip-times/1007/3"))
        .and(query_param("episodeLength", length))
        .respond_with(response)
        .mount(&world.server)
        .await;
}

/// The lengths that AniSkip was asked about.
async fn asked(world: &World) -> Vec<String> {
    let requests = world.server.received_requests().await.unwrap();
    requests
        .iter()
        .filter(|request| request.url.path().starts_with("/v2/"))
        .map(|request| {
            let mut pairs = request.url.query_pairs();
            pairs
                .find(|(name, _)| name == "episodeLength")
                .unwrap()
                .1
                .into()
        })
        .collect()
}

async fn segments(world: &World, duration: Option<f64>) -> Vec<(SegmentKind, f64)> {
    let three = episode("3");
    let segments = world.catalog.skip_segments(SHOW, &three, duration).await;
    segments.iter().map(|one| (one.kind, one.start)).collect()
}

#[tokio::test]
async fn found_times_are_read_and_kept() {
    let world = world().await;
    let backwards = json!({
        "interval": { "startTime": 50.0, "endTime": 40.0 },
        "skipType": "op", "skipId": "x", "episodeLength": 1420.0
    });
    let answer = found(&[
        segment("op", 60.5, 1420.0),
        segment("mixed-ed", 1300.0, 1420.0),
        segment("a-new-kind", 5.0, 1420.0),
        backwards,
    ]);
    answers(&world, "0", answer).await;

    let expected = [(SegmentKind::Op, 60.5), (SegmentKind::MixedEd, 1300.0)];
    assert_eq!(segments(&world, None).await, expected);
    assert_eq!(segments(&world, Some(1424.0)).await, expected);
    assert_eq!(asked(&world).await, ["0"]);

    // Nothing but the show, the episode, the length and the kinds wanted.
    let requests = world.server.received_requests().await.unwrap();
    let request = requests.last().unwrap();
    assert_eq!(
        request.url.query(),
        Some("types=op&types=ed&types=mixed-op&types=mixed-ed&types=recap&episodeLength=0")
    );
}

#[tokio::test]
async fn times_of_another_cut_are_asked_for_once_more() {
    let world = world().await;
    answers(&world, "0", found(&[segment("op", 60.0, 1420.0)])).await;
    answers(&world, "1500", found(&[segment("op", 95.0, 1490.0)])).await;
    answers(&world, "1300", none()).await;

    // At the start nobody knows how long the file is.
    assert_eq!(segments(&world, None).await, [(SegmentKind::Op, 60.0)]);
    let closer = [(SegmentKind::Op, 95.0)];
    assert_eq!(segments(&world, Some(1500.2)).await, closer);
    assert_eq!(segments(&world, Some(1500.2)).await, closer);
    assert_eq!(asked(&world).await, ["0", "1500"]);

    // None for a third cut: what is known stays.
    assert_eq!(segments(&world, Some(1300.0)).await, closer);
    assert_eq!(segments(&world, Some(1300.0)).await, closer);
    assert_eq!(asked(&world).await, ["0", "1500", "1300"]);
}

/// There is room for the times of one cut only.
#[tokio::test]
async fn times_that_were_replaced_can_be_asked_for_again() {
    let world = world().await;
    answers(&world, "0", found(&[segment("op", 60.0, 1420.0)])).await;
    answers(&world, "1500", found(&[segment("op", 95.0, 1500.0)])).await;
    answers(&world, "1300", found(&[segment("op", 20.0, 1300.0)])).await;
    for _ in 0..2 {
        let long = segments(&world, Some(1500.0)).await;
        assert_eq!(long, [(SegmentKind::Op, 95.0)]);
        let short = segments(&world, Some(1300.0)).await;
        assert_eq!(short, [(SegmentKind::Op, 20.0)]);
    }
}

#[tokio::test]
async fn a_cut_whose_question_failed_is_asked_about_again() {
    let world = world().await;
    answers(&world, "0", found(&[segment("op", 60.0, 1420.0)])).await;
    Mock::given(method("GET"))
        .and(query_param("episodeLength", "1500"))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(1)
        .mount(&world.server)
        .await;
    answers(&world, "1500", found(&[segment("op", 95.0, 1500.0)])).await;

    let first = segments(&world, Some(1500.0)).await;
    assert_eq!(first, [(SegmentKind::Op, 60.0)]);
    let second = segments(&world, Some(1500.0)).await;
    assert_eq!(second, [(SegmentKind::Op, 95.0)]);
}

#[tokio::test]
async fn no_times_are_kept_for_a_day_and_found_ones_for_thirty() {
    let world = world().await;
    let database = &world.database;
    let three = episode("3");
    let stored = [StoredSegment {
        kind: SegmentKind::Op,
        start: 1.0,
        end: 2.0,
        episode_length: 1420.0,
    }];
    answers(&world, "0", none()).await;
    let store = async |segments: &[StoredSegment], age: i64| {
        let at = unix_now() - age;
        database
            .put_skip_times(MAL, &three, segments, at)
            .await
            .unwrap();
    };

    store(&stored, 30 * DAY - 60).await;
    assert_eq!(segments(&world, None).await.len(), 1);
    store(&[], DAY - 60).await;
    assert!(segments(&world, None).await.is_empty());
    assert!(asked(&world).await.is_empty());

    store(&stored, 30 * DAY).await;
    assert!(segments(&world, None).await.is_empty());
    assert_eq!(asked(&world).await.len(), 1);
    // That there are none is kept too, but only so long.
    assert!(segments(&world, None).await.is_empty());
    assert_eq!(asked(&world).await.len(), 1);
    store(&[], DAY).await;
    assert!(segments(&world, None).await.is_empty());
    assert_eq!(asked(&world).await.len(), 2);
}

#[tokio::test]
async fn an_error_is_no_answer_and_is_not_kept() {
    for response in [
        ResponseTemplate::new(500),
        ResponseTemplate::new(429),
        ResponseTemplate::new(200).set_body_string("<html>"),
    ] {
        let world = world().await;
        answers(&world, "0", response).await;
        assert!(segments(&world, None).await.is_empty());
        assert!(segments(&world, None).await.is_empty());
        assert_eq!(asked(&world).await.len(), 2);
        let kept = world.database.skip_times(MAL, &episode("3")).await.unwrap();
        assert_eq!(kept, None);
    }
}

#[tokio::test]
async fn aniskip_is_given_five_seconds() {
    let world = world().await;
    let late = found(&[segment("op", 60.0, 1420.0)]).set_delay(Duration::from_secs(3600));
    answers(&world, "0", late).await;

    // Held still, or the clock would run on while the mock server works.
    let (release, held) = channel::<()>();
    tokio::task::spawn_blocking(move || held.recv());
    let ask = segments(&world, None);
    tokio::pin!(ask);
    while asked(&world).await.is_empty() {
        tokio::select! {
            biased;
            _ = &mut ask => unreachable!("nothing has answered"),
            () = tokio::task::yield_now() => {}
        }
    }
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(6)).await;
    assert!(ask.await.is_empty());
    drop(release);
}

#[tokio::test]
async fn nobody_is_asked_without_a_reason() {
    let world = world().await;
    let ask = async |show: u32, number: &str| {
        let (show, episode) = (AnilistId(show), episode(number));
        let segments = world.catalog.skip_segments(show, &episode, None).await;
        assert!(segments.is_empty());
    };
    ask(SHOW.0, "12.5").await;
    ask(SHOW.0, "0").await;
    // A show without a known MAL ID.
    ask(99, "3").await;

    let settings = &world.settings;
    settings
        .set("playback.skip_times", &json!(false))
        .await
        .unwrap();
    let kept = [StoredSegment {
        kind: SegmentKind::Op,
        start: 1.0,
        end: 2.0,
        episode_length: 1420.0,
    }];
    let database = &world.database;
    database
        .put_skip_times(MAL, &episode("3"), &kept, unix_now())
        .await
        .unwrap();
    ask(SHOW.0, "3").await;
    assert!(asked(&world).await.is_empty());
}

#[tokio::test]
async fn the_length_of_an_episode_is_known_from_its_skip_times() {
    let world = world().await;
    let length = async |number| world.catalog.known_length(SHOW, &episode(number)).await;
    assert_eq!(length("3").await, None);
    let answer = found(&[
        segment("op", 60.5, 1420.0),
        segment("ed", 1300.0, 1418.0),
        segment("recap", 0.0, 0.0),
    ]);
    answers(&world, "0", answer).await;
    segments(&world, None).await;
    assert_eq!(length("3").await, Some(1418.0));
    assert_eq!(length("4").await, None);
    assert_eq!(asked(&world).await, ["0"]);
}
