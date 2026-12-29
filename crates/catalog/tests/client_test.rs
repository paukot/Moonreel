// SPDX-License-Identifier: GPL-3.0-or-later

//! The queries, their batching and what becomes of each kind of answer.

#![allow(clippy::unwrap_used)]

mod common;

use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use moonreel_catalog::CatalogError;
use moonreel_catalog::anilist::{AnilistClient, Limiter, Priority};
use moonreel_common::error::{CommandError, ErrorParam};
use moonreel_common::http::{Connection, HttpClient};
use moonreel_common::ids::{AnilistId, MalId};
use serde_json::{Value, json};
use wiremock::matchers::method;
use wiremock::{Mock, ResponseTemplate};

use common::{World, media};

fn client(world: &World) -> AnilistClient {
    client_behind(world, Limiter::default())
}

fn client_behind(world: &World, limiter: Limiter) -> AnilistClient {
    let http = HttpClient::for_tests(&world.server.address().to_string()).unwrap();
    let endpoint = format!("{}/graphql", world.server.uri());
    AnilistClient::new(Connection::new(Some(http)), endpoint, limiter)
}

/// A paused clock moves on by itself when everything waits, and waiting for the mock server
/// looks just like that. It stands still while a blocking task runs, here until this is
/// dropped, and then moves only when a test says so.
struct StillClock {
    _release: Sender<()>,
}

impl StillClock {
    fn new() -> Self {
        let (release, held) = channel();
        tokio::task::spawn_blocking(move || held.recv());
        Self { _release: release }
    }
}

fn text(query: &Value) -> &str {
    query["query"].as_str().unwrap()
}

#[tokio::test]
async fn a_show_is_asked_by_id_without_an_adult_filter_and_cleaned() {
    let world = World::new().await;
    let mut show = media(7);
    show["description"] = json!("A keeper.<br>And &amp; a lamp.");
    show["bannerImage"] = json!("https://s4.anilist.co/banner.jpg");
    show["startDate"] = json!({ "year": 2026, "month": 10, "day": null });
    show["relations"] = json!({ "edges": [
        { "relationType": "SEQUEL", "node": {
            "id": 8, "type": "ANIME", "format": "MOVIE", "isAdult": false,
            "title": { "romaji": "Tou no Yoru", "english": null } } },
        { "relationType": "ADAPTATION", "node": {
            "id": 9, "type": "MANGA", "format": "MANGA", "isAdult": false, "title": null } },
        { "relationType": "SIDE_STORY", "node": {
            "id": 10, "type": "ANIME", "format": "OVA", "isAdult": true, "title": null } }
    ]});
    world.answers(json!({ "Media": show })).await;

    let show = client(&world)
        .detail(AnilistId(7), Priority::Visible)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(show.synopsis.as_deref(), Some("A keeper.\nAnd & a lamp."));
    assert_eq!(show.start_date.as_deref(), Some("2026-10"));
    let related: Vec<_> = show.relations.iter().map(|r| r.anilist_id.0).collect();
    assert_eq!(related, [8]);
    let sent = &world.queries().await[0];
    assert_eq!(sent["variables"], json!({ "id": 7 }));
    assert!(text(sent).contains("Media(id: $id, type: ANIME)"));
    assert!(!text(sent).contains("isAdult: false"));
    assert!(text(sent).contains("description(asHtml: false)"));
}

#[tokio::test]
async fn an_adult_entry_is_nothing() {
    let world = World::new().await;
    let mut show = media(7);
    show["isAdult"] = json!(true);
    world.answers(json!({ "Media": show })).await;

    let show = client(&world).detail(AnilistId(7), Priority::Visible).await;

    assert_eq!(show.unwrap(), None);
}

#[tokio::test]
async fn shows_are_asked_by_their_myanimelist_ids_fifty_to_a_request() {
    let world = World::new().await;
    let mut known = media(1);
    known["idMal"] = json!(101);
    let mut adult = media(2);
    adult["idMal"] = json!(102);
    adult["isAdult"] = json!(true);
    world
        .answers(json!({ "Page": { "media": [known, adult] } }))
        .await;
    let ids: Vec<_> = (101..=160).map(MalId).collect();

    let found = client(&world)
        .by_mal_ids(&ids, Priority::Background)
        .await
        .unwrap();

    let kept: Vec<_> = found
        .iter()
        .map(|show| (show.mal_id, show.anilist_id))
        .collect();
    assert_eq!(kept, [(Some(MalId(101)), AnilistId(1)); 2]);
    let sent = world.queries().await;
    let lengths: Vec<_> = sent
        .iter()
        .map(|query| query["variables"]["ids"].as_array().unwrap().len())
        .collect();
    assert_eq!(lengths, [50, 10]);
    assert!(text(&sent[0]).contains("media(idMal_in: $ids, type: ANIME)"));
}

#[tokio::test]
async fn ids_go_fifty_to_a_request_and_adult_ones_are_dropped() {
    let world = World::new().await;
    let mut adult = media(2);
    adult["isAdult"] = json!(true);
    world
        .answers(json!({ "Page": { "media": [media(1), adult] } }))
        .await;
    let ids: Vec<_> = (1..=60).map(AnilistId).collect();

    let found = client(&world)
        .by_ids(&ids, Priority::Visible)
        .await
        .unwrap();

    assert_eq!(found.adult, [AnilistId(2), AnilistId(2)]);
    let kept: Vec<_> = found.shows.iter().map(|show| show.anilist_id.0).collect();
    assert_eq!(kept, [1, 1]);
    let sent = world.queries().await;
    let lengths: Vec<_> = sent
        .iter()
        .map(|query| query["variables"]["ids"].as_array().unwrap().len())
        .collect();
    assert_eq!(lengths, [50, 10]);
    assert!(text(&sent[0]).contains("Page(perPage: 50)"));
    assert!(!text(&sent[0]).contains("isAdult: false"));
}

#[tokio::test]
async fn ten_titles_share_a_request_and_go_in_as_variables() {
    let world = World::new().await;
    let data: serde_json::Map<String, Value> = (0..10)
        .map(|at| (format!("q{at}"), json!({ "media": [media(at + 1)] })))
        .collect();
    world.answers(data.into()).await;
    let titles: Vec<String> = (0..12).map(|at| format!("Title \"{at}\" {{}}")).collect();

    let found = client(&world)
        .by_titles(&titles, Priority::Background)
        .await
        .unwrap();

    assert_eq!(found.len(), 12);
    assert_eq!(found[1][0].anilist_id, AnilistId(2));
    let sent = world.queries().await;
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0]["variables"]["t9"], json!("Title \"9\" {}"));
    assert_eq!(
        sent[1]["variables"],
        json!({ "t0": titles[10], "t1": titles[11] })
    );
    assert!(text(&sent[0]).contains("q9: Page(perPage: 8)"));
    assert!(text(&sent[0]).contains("media(search: $t9, type: ANIME, isAdult: false)"));
    assert!(!text(&sent[0]).contains("Title"));
}

#[tokio::test]
async fn the_home_lists_come_in_one_request_and_only_those_asked_for() {
    let world = World::new().await;
    world
        .answers(json!({ "trending": { "media": [media(1)] }, "season": { "media": [] } }))
        .await;
    let client = client(&world);

    let both = client
        .home(true, Some(("FALL", 2026)), Priority::Visible)
        .await
        .unwrap();
    client.home(true, None, Priority::Visible).await.unwrap();

    assert_eq!(both.trending.unwrap().len(), 1);
    assert_eq!(both.season.unwrap().len(), 0);
    let sent = world.queries().await;
    assert_eq!(
        sent[0]["variables"],
        json!({ "season": "FALL", "year": 2026 })
    );
    assert!(text(&sent[0]).contains("trending: Page(perPage: 20)"));
    assert!(text(&sent[0]).contains("sort: TRENDING_DESC, isAdult: false"));
    assert!(text(&sent[0]).contains("season: Page(perPage: 50)"));
    assert!(text(&sent[0]).contains("sort: POPULARITY_DESC, isAdult: false"));
    // A declared variable that nothing uses would be an error.
    assert!(!text(&sent[1]).contains("$season"));
    assert!(!text(&sent[1]).contains("season:"));
}

#[tokio::test]
async fn one_429_is_waited_out_and_a_second_one_is_told() {
    let world = World::new().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "0"))
        .up_to_n_times(1)
        .mount(&world.server)
        .await;
    world.answers(json!({ "Media": media(7) })).await;

    let show = client(&world).detail(AnilistId(7), Priority::Visible).await;

    assert!(show.unwrap().is_some());
    assert_eq!(world.queries().await.len(), 2);

    let world = World::new().await;
    world
        .answers_with(ResponseTemplate::new(429).insert_header("retry-after", "0"))
        .await;

    let error = client(&world)
        .detail(AnilistId(7), Priority::Visible)
        .await
        .unwrap_err();

    assert_eq!(world.queries().await.len(), 2);
    let error = CommandError::from(error);
    assert_eq!(error.code, "catalog.rate_limited");
    assert_eq!(error.params["seconds"], ErrorParam::Number(0.0));
}

#[tokio::test(start_paused = true)]
async fn a_429_holds_every_request_for_as_long_as_it_names() {
    let _still = StillClock::new();
    // What the header says, and how long nothing is sent then.
    for (named, seconds) in [(Some("30"), 30), (None, 60), (Some("7200"), 3600)] {
        let world = World::new().await;
        let mut refusal = ResponseTemplate::new(429);
        if let Some(named) = named {
            refusal = refusal.insert_header("retry-after", named);
        }
        Mock::given(method("POST"))
            .respond_with(refusal)
            .up_to_n_times(1)
            .mount(&world.server)
            .await;
        world.answers(json!({ "Media": media(7) })).await;
        let limiter = Limiter::default();
        let client = client_behind(&world, limiter.clone());
        let held = Duration::from_secs(seconds);

        let call =
            tokio::spawn(async move { client.detail(AnilistId(7), Priority::Visible).await });
        while limiter.held_for().is_zero() && !call.is_finished() {
            tokio::task::yield_now().await;
        }

        assert_eq!(limiter.held_for(), held, "{named:?}");
        // Timers are kept to the millisecond.
        tokio::time::advance(held + Duration::from_millis(1)).await;
        assert!(call.await.unwrap().unwrap().is_some());
        assert_eq!(world.queries().await.len(), 2);
    }
}

#[tokio::test(start_paused = true)]
async fn few_requests_left_hold_the_next_ones_for_a_minute() {
    let _still = StillClock::new();
    for (left, seconds) in [("4", 0), ("3", 60)] {
        let world = World::new().await;
        let answer = ResponseTemplate::new(200)
            .insert_header("x-ratelimit-remaining", left)
            .set_body_json(json!({ "data": { "Media": media(7) } }));
        world.answers_with(answer).await;
        let limiter = Limiter::default();

        let show = client_behind(&world, limiter.clone())
            .detail(AnilistId(7), Priority::Visible)
            .await;

        assert!(show.unwrap().is_some());
        assert_eq!(
            limiter.held_for(),
            Duration::from_secs(seconds),
            "{left} left"
        );
    }
}

#[tokio::test]
async fn each_bad_answer_has_its_code() {
    let not_found = json!({
        "errors": [{ "message": "Not Found.", "status": 404 }],
        "data": { "Media": null }
    });
    let refused = json!({ "errors": [{ "message": "Max query complexity", "status": 400 }] });
    for (response, code) in [
        (
            ResponseTemplate::new(404).set_body_json(not_found),
            "catalog.not_found",
        ),
        (ResponseTemplate::new(502), "catalog.network"),
        (
            ResponseTemplate::new(400).set_body_json(refused),
            "catalog.bad_response",
        ),
        (
            ResponseTemplate::new(200).set_body_string("<html>maintenance</html>"),
            "catalog.bad_response",
        ),
        (
            ResponseTemplate::new(200).set_body_json(json!({ "data": { "Media": { "id": 7 } } })),
            "catalog.bad_response",
        ),
    ] {
        let world = World::new().await;
        world.answers_with(response).await;

        let error = client(&world)
            .detail(AnilistId(7), Priority::Visible)
            .await
            .unwrap_err();

        assert_eq!(CommandError::from(error).code, code);
    }
}

#[tokio::test]
async fn without_a_connection_nothing_is_asked() {
    let world = World::new().await;
    let endpoint = format!("{}/graphql", world.server.uri());
    let client = AnilistClient::new(Connection::default(), endpoint, Limiter::default());

    let error = client.detail(AnilistId(7), Priority::Visible).await;

    assert!(matches!(error, Err(CatalogError::Network(_))));
    assert!(world.queries().await.is_empty());
}

#[tokio::test]
async fn each_request_reports_whether_it_got_there() {
    let world = World::new().await;
    world.answers(json!({ "Media": media(7) })).await;
    let there = client(&world);
    let mut reports = there.reach();

    there.detail(AnilistId(7), Priority::Visible).await.unwrap();

    assert!(reports.has_changed().unwrap());
    assert!(*reports.borrow_and_update());

    // Bound and let go of, so nothing listens there.
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = free.local_addr().unwrap();
    drop(free);
    let http = HttpClient::for_tests(&address.to_string()).unwrap();
    let endpoint = format!("http://{address}/graphql");
    let gone = AnilistClient::new(Connection::new(Some(http)), endpoint, Limiter::default());
    let reports = gone.reach();

    let error = gone.detail(AnilistId(7), Priority::Visible).await;

    assert!(matches!(error, Err(CatalogError::Network(_))));
    assert!(!*reports.borrow());
}

#[tokio::test]
async fn a_check_sends_one_small_request_that_says_whether_anilist_is_reached() {
    let world = World::new().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "data": { "GenreCollection": [] } })),
        )
        .expect(1)
        .mount(&world.server)
        .await;
    let client = client(&world);
    let mut reach = client.reach();

    client.check().await.unwrap();

    assert!(reach.has_changed().unwrap() && *reach.borrow_and_update());
}

/// Whether the client has said that AniList answers again, and nobody has heard it yet.
async fn woken(client: &AnilistClient) -> bool {
    tokio::select! {
        biased;
        () = client.recovered() => true,
        () = std::future::ready(()) => false,
    }
}

#[tokio::test]
async fn the_first_answer_after_a_failure_is_told_once_and_a_failure_never() {
    let world = World::new().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(2)
        .mount(&world.server)
        .await;
    world.answers(json!({ "GenreCollection": [] })).await;
    let client = client(&world);

    for _ in 0..2 {
        client.check().await.unwrap_err();
        assert!(!woken(&client).await);
    }
    client.check().await.unwrap();
    assert!(woken(&client).await);
    client.check().await.unwrap();
    assert!(!woken(&client).await);
}

#[tokio::test]
async fn discover_omits_null_filter_variables() {
    let world = World::new().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": {
                "Page": {
                    "pageInfo": { "currentPage": 1, "hasNextPage": false, "total": 0 },
                    "media": []
                }
            }
        })))
        .expect(1)
        .mount(&world.server)
        .await;
    let client = client(&world);

    let filter = moonreel_catalog::anilist::DiscoverQuery {
        search: Some("frieren".into()),
        genre: None,
        season: None,
        year: None,
        format: None,
        status: None,
        sort: Some("trending".into()),
        page: Some(1),
    };
    client.discover(&filter, Priority::Visible).await.unwrap();

    let requests = world.server.received_requests().await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&requests[0].body).unwrap();
    let vars = body["variables"].as_object().unwrap();
    assert_eq!(vars.get("search"), Some(&json!("frieren")));
    assert_eq!(vars.get("sort"), Some(&json!(["SEARCH_MATCH"])));
    for omitted in ["genre", "season", "seasonYear", "format", "status"] {
        assert!(!vars.contains_key(omitted), "must omit null {omitted}");
    }
}
