// SPDX-License-Identifier: GPL-3.0-or-later

//! The queries, their batching and what becomes of each kind of answer.

#![allow(clippy::unwrap_used)]

mod common;

use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use moonreel_catalog::CatalogError;
use moonreel_catalog::anilist::{
    AnilistClient, DiscoverQuery, Limiter, ListQuery, Priority, ShowSet,
};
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
async fn named_lists_come_in_one_request_and_only_those_asked_for() {
    let world = World::new().await;
    world
        .answers(json!({
            "trending": { "media": [media(1)] },
            "season": { "media": [] },
            "genre2": { "media": [media(2)] }
        }))
        .await;
    let client = client(&world);
    let season = ListQuery::Season {
        name: "FALL",
        year: 2026,
    };
    let genre = ListQuery::Genre("Drama".into());

    let lists = client
        .lists(&[ListQuery::Trending, season, genre], Priority::Visible)
        .await
        .unwrap();
    client
        .lists(&[ListQuery::Trending], Priority::Visible)
        .await
        .unwrap();

    let sizes: Vec<_> = lists.iter().map(Vec::len).collect();
    assert_eq!(sizes, [1, 0, 1]);
    let sent = world.queries().await;
    assert_eq!(
        sent[0]["variables"],
        json!({ "season": "FALL", "seasonYear": 2026, "genre2": "Drama" })
    );
    assert!(text(&sent[0]).contains("trending: Page(perPage: 20)"));
    assert!(text(&sent[0]).contains("sort: TRENDING_DESC, isAdult: false"));
    assert!(text(&sent[0]).contains("season: Page(perPage: 50)"));
    assert!(text(&sent[0]).contains("sort: POPULARITY_DESC, isAdult: false"));
    assert!(text(&sent[0]).contains("genre: $genre2"));
    // A declared variable that nothing uses would be an error.
    assert!(text(&sent[1]).starts_with("query { trending:"));
}

#[tokio::test]
async fn a_list_that_was_asked_for_and_is_not_there_is_a_bad_answer() {
    let world = World::new().await;
    world.answers(json!({ "trending": null })).await;

    let asked = [ListQuery::Popular];
    let lists = client(&world).lists(&asked, Priority::Visible).await;

    assert!(matches!(lists, Err(CatalogError::BadResponse(_))));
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

/// A page of the filtered catalog without shows.
fn no_page() -> Value {
    json!({ "Page": {
        "pageInfo": { "currentPage": 1, "hasNextPage": false, "total": 0 },
        "media": []
    } })
}

#[tokio::test]
async fn discover_leaves_out_the_filters_that_are_not_set() {
    let world = World::new().await;
    world.answers(no_page()).await;
    let filter = DiscoverQuery {
        search: Some(" frieren ".into()),
        sort: Some("trending".into()),
        ..Default::default()
    };

    let page = client(&world)
        .discover(&filter, &ShowSet::All, Priority::Visible)
        .await
        .unwrap();

    assert!(!page.has_next_page);
    let sent = &world.queries().await[0];
    assert_eq!(
        sent["variables"],
        json!({ "page": 1, "perPage": 24, "sort": ["SEARCH_MATCH"], "search": "frieren" })
    );
    assert!(
        text(sent).contains("media(type: ANIME, isAdult: false, sort: $sort, search: $search)")
    );
}

#[tokio::test]
async fn discover_sends_every_filter_with_both_ends_of_a_range_in_it() {
    let world = World::new().await;
    world.answers(no_page()).await;
    let words = |word: &str| vec![word.to_owned()];
    let filter = DiscoverQuery {
        genres: vec!["Drama".into(), "Mystery".into()],
        tags: words("Ships"),
        without_tags: words("Gore"),
        season: Some("FALL".into()),
        year: Some(2026),
        year_from: Some(2020),
        year_to: Some(2026),
        formats: words("TV"),
        statuses: words("FINISHED"),
        sources: words("MANGA"),
        country: Some("JP".into()),
        score_from: Some(70),
        score_to: Some(100),
        // Nothing is below it, and AniList knows no number before 0.
        episodes_from: Some(0),
        episodes_to: Some(13),
        minutes_from: Some(20),
        minutes_to: Some(30),
        sort: Some("newest".into()),
        page: Some(3),
        ..Default::default()
    };

    client(&world)
        .discover(
            &filter,
            &ShowSet::These(vec![AnilistId(4)]),
            Priority::Visible,
        )
        .await
        .unwrap();

    assert_eq!(
        world.queries().await[0]["variables"],
        json!({
            "page": 3,
            "perPage": 24,
            "sort": ["START_DATE_DESC"],
            "genre_in": ["Drama", "Mystery"],
            "tag_in": ["Ships"],
            "tag_not_in": ["Gore"],
            "season": "FALL",
            "seasonYear": 2026,
            "startDate_greater": 20_199_999,
            "startDate_lesser": 20_270_000,
            "format_in": ["TV"],
            "status_in": ["FINISHED"],
            "source_in": ["MANGA"],
            "countryOfOrigin": "JP",
            "averageScore_greater": 69,
            "averageScore_lesser": 101,
            "episodes_lesser": 14,
            "duration_greater": 19,
            "duration_lesser": 31,
            "id_in": [4]
        })
    );
}

#[tokio::test]
async fn the_shows_of_a_studio_are_filtered_here() {
    let world = World::new().await;
    let show = |id: u32, changes: Value| {
        let mut show = media(id);
        show["type"] = json!("ANIME");
        show["source"] = json!("MANGA");
        show["countryOfOrigin"] = json!("JP");
        show["startDate"] = json!({ "year": 2026, "month": 10, "day": 1 });
        show["tags"] = json!([{ "name": "Ships", "rank": 90 }]);
        for (name, value) in changes.as_object().unwrap() {
            show[name] = value.clone();
        }
        show
    };
    let shows = [
        show(1, json!({})),
        show(2, json!({ "genres": ["Comedy"] })),
        show(
            3,
            json!({ "tags": [{ "name": "Ships" }, { "name": "Gore" }] }),
        ),
        show(4, json!({ "averageScore": null })),
        show(
            5,
            json!({ "startDate": { "year": 2019, "month": null, "day": null } }),
        ),
        show(6, json!({ "source": "ORIGINAL" })),
        show(7, json!({ "countryOfOrigin": "CN" })),
        show(8, json!({ "episodes": 26 })),
        show(9, json!({ "format": "MOVIE" })),
        show(10, json!({ "type": "MANGA" })),
        show(11, json!({ "isAdult": true })),
        show(12, json!({ "tags": [] })),
    ];
    world
        .answers(json!({ "Studio": {
            "id": 3, "name": "Studio", "isAnimationStudio": true,
            "media": {
                "pageInfo": { "currentPage": 2, "hasNextPage": true, "total": 60 },
                "nodes": shows
            }
        } }))
        .await;
    let filter = DiscoverQuery {
        search: Some("lightHOUSE".into()),
        genres: vec!["Drama".into()],
        tags: vec!["Ships".into()],
        without_tags: vec!["Gore".into()],
        year_from: Some(2020),
        formats: vec!["TV".into()],
        sources: vec!["MANGA".into()],
        country: Some("JP".into()),
        score_from: Some(50),
        episodes_to: Some(12),
        studio: Some(3),
        sort: Some("score".into()),
        page: Some(2),
        ..Default::default()
    };

    let page = client(&world)
        .discover(&filter, &ShowSet::All, Priority::Visible)
        .await
        .unwrap();

    let ids: Vec<_> = page.shows.iter().map(|show| show.anilist_id.0).collect();
    assert_eq!(ids, [1]);
    assert_eq!((page.current_page, page.has_next_page), (2, true));
    // What only the filter needed is not kept: the show's page asks for all of it.
    assert!(page.shows[0].extra.tags.is_empty());
    let sent = &world.queries().await[0];
    assert_eq!(
        sent["variables"],
        json!({ "id": 3, "page": 2, "sort": ["SCORE_DESC"] })
    );
}

#[tokio::test]
async fn a_show_brings_its_numbers_links_and_reviews() {
    let world = World::new().await;
    let mut show = media(7);
    show["description"] = json!("Night. ".repeat(60));
    show["studios"] = json!({ "edges": [
        { "isMain": true, "node": { "id": 3, "name": "Studio" } },
        { "isMain": false, "node": { "id": 4, "name": "Producer" } }
    ] });
    show["characters"] = json!({ "edges": [{
        "role": "MAIN",
        "node": { "id": 11, "name": { "full": "Keeper" }, "image": { "medium": "k" } },
        "voiceActors": [{
            "id": 12, "name": { "full": "Voice" }, "languageV2": "Japanese", "image": null
        }]
    }] });
    show["staff"] = json!({ "edges": [{
        "role": "Director", "node": { "id": 13, "name": { "full": "Someone" }, "image": null }
    }] });
    show["relations"] = json!({ "edges": [{ "relationType": "SEQUEL", "node": {
        "id": 8, "type": "ANIME", "format": "TV", "isAdult": false,
        "title": { "romaji": "Next", "english": null },
        "coverImage": { "large": "cover", "color": "#123456" }
    } }] });
    show["rankings"] = json!([{
        "rank": 3, "type": "RATED", "format": "TV", "year": 2026, "season": null, "allTime": false
    }]);
    show["stats"] = json!({
        "scoreDistribution": [{ "score": 80, "amount": 5 }],
        "statusDistribution": [{ "status": "CURRENT", "amount": 9 }]
    });
    let link = |site: &str, url: Value, disabled: bool| {
        json!({ "site": site, "url": url, "type": "INFO", "language": null,
                "isDisabled": disabled })
    };
    show["externalLinks"] = json!([
        link("Official", json!("https://example.org"), false),
        link("Gone", json!("https://example.com"), true),
        link("Script", json!("javascript:alert(1)"), false),
        link("Empty", json!(null), false)
    ]);
    let review = |id: u32, private: bool| {
        json!({ "id": id, "summary": "Good", "score": 80, "rating": 4, "ratingAmount": 6,
                "private": private, "user": { "name": "someone" } })
    };
    show["reviews"] = json!({ "nodes": [review(21, false), review(22, true)] });
    world.answers(json!({ "Media": show })).await;

    let show = client(&world).detail(AnilistId(7), Priority::Visible).await;

    let show = show.unwrap().unwrap();
    // A page keeps all of the story.
    assert_eq!(show.synopsis.unwrap().chars().count(), 60 * 7 - 1);
    assert_eq!(show.relations[0].cover_url.as_deref(), Some("cover"));
    let extra = show.extra;
    let ids = [extra.studios[0].id, extra.producers[0].id];
    assert_eq!(ids, [Some(3), Some(4)]);
    let character = &extra.characters[0];
    assert_eq!((character.id, character.va_id), (Some(11), Some(12)));
    assert_eq!(character.va_lang.as_deref(), Some("Japanese"));
    assert_eq!(extra.staff[0].id, Some(13));
    let ranking = &extra.rankings[0];
    assert_eq!((ranking.rank, ranking.year), (3, Some(2026)));
    let score = &extra.score_distribution[0];
    assert_eq!((score.score, score.amount), (80, 5));
    assert_eq!(extra.status_distribution[0].status, "CURRENT");
    let links: Vec<_> = extra.external_links.iter().map(|link| &link.site).collect();
    assert_eq!(links, ["Official"]);
    let reviews: Vec<_> = extra.reviews.iter().map(|review| review.id).collect();
    assert_eq!(reviews, [21]);
    assert_eq!((extra.reviews[0].rating, extra.reviews[0].votes), (4, 6));
}

#[tokio::test]
async fn a_list_brings_only_the_start_of_the_story() {
    let world = World::new().await;
    let mut show = media(7);
    show["description"] = json!("Night. ".repeat(60));
    world
        .answers(json!({ "trending": { "media": [show] } }))
        .await;

    let asked = [ListQuery::Trending];
    let lists = client(&world).lists(&asked, Priority::Visible).await;

    let synopsis = lists.unwrap()[0][0].show.synopsis.clone().unwrap();
    assert!(synopsis.ends_with("Night.…"), "{synopsis}");
    assert!(synopsis.chars().count() <= 301);
}
