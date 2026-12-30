// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

//! What the two clients send and read, against a local mock server.

mod common;

use std::sync::Arc;
use std::time::Duration;

use moonreel_common::http::{Connection, HttpClient};
use moonreel_common::ids::AnilistId;
use moonreel_common::limiter::Limiter;
use moonreel_common::time::unix_now;
use moonreel_storage::{
    EntryDetails, LibraryPatch, LibraryStatus, ScoreFormat, TrackerAccount, TrackerKind,
};
use moonreel_trackers::anilist::AnilistTracker;
use moonreel_trackers::mal::{LINK_REDIRECT_URI, MalTracker};
use moonreel_trackers::secrets::{MemoryTokenStore, StoredTokens, TokenStore};
use moonreel_trackers::{
    Change, Client, EntryPatch, Line, LoginStart, SyncReport, Tracker, TrackerError,
};
use serde_json::{Value, json};
use wiremock::matchers::{body_string_contains, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{Desk, FakeLookup, StillClock, account, change, database, keep, know_show, sync_all};
use moonreel_trackers::orchestrator::Pull;

fn signed_in(tracker: TrackerKind) -> Arc<dyn TokenStore> {
    let tokens = MemoryTokenStore::default();
    let stored = StoredTokens {
        access_token: "token".into(),
        refresh_token: None,
        expires_at: None,
        lasts_s: None,
    };
    tokens.set(tracker, &stored).unwrap();
    Arc::new(tokens)
}

fn line(server: &MockServer, limiter: Limiter) -> Line {
    let http = HttpClient::for_tests(&server.address().to_string()).unwrap();
    Line::new(Connection::new(Some(http)), limiter)
}

fn anilist(server: &MockServer) -> AnilistTracker {
    anilist_behind(server, Limiter::default())
}

fn anilist_behind(server: &MockServer, limiter: Limiter) -> AnilistTracker {
    AnilistTracker::new(line(server, limiter), signed_in(TrackerKind::Anilist))
        .with_endpoint(format!("{}/graphql", server.uri()))
}

fn mal(server: &MockServer) -> MalTracker {
    let line = line(server, Limiter::default());
    MalTracker::new(line, signed_in(TrackerKind::Mal))
        .with_endpoints(format!("{}/token", server.uri()), server.uri())
}

fn patch(score: Change<Option<u8>>, rewatches: Option<u32>, status: LibraryStatus) -> EntryPatch {
    EntryPatch {
        status,
        progress: 4,
        score,
        details: EntryDetails {
            rewatches,
            ..EntryDetails::default()
        },
    }
}

/// The bodies of the requests a server got, in their order.
async fn bodies(server: &MockServer) -> Vec<String> {
    let requests = server.received_requests().await.unwrap();
    requests
        .iter()
        .map(|request| String::from_utf8(request.body.clone()).unwrap())
        .collect()
}

#[tokio::test]
async fn t3_anilist_is_sent_no_score_and_no_count_that_are_to_stay() {
    let server = MockServer::start().await;
    let saved = json!({ "data": { "SaveMediaListEntry": {
        "id": 11, "mediaId": 5, "status": "REPEATING", "progress": 4,
        "score": 90, "repeat": 2, "updatedAt": 700
    }}});
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(saved))
        .mount(&server)
        .await;
    let client = anilist(&server);
    let account = account(TrackerKind::Anilist);

    let kept = client
        .upsert(
            &account,
            "5",
            &patch(Change::Keep, None, LibraryStatus::Rewatching),
        )
        .await
        .unwrap();
    client
        .upsert(
            &account,
            "5",
            &patch(Change::Set(Some(80)), Some(3), LibraryStatus::Watching),
        )
        .await
        .unwrap();
    client
        .upsert(
            &account,
            "5",
            &patch(Change::Set(None), None, LibraryStatus::Watching),
        )
        .await
        .unwrap();

    let sent: Vec<Value> = bodies(&server)
        .await
        .iter()
        .map(|body| serde_json::from_str::<Value>(body).unwrap()["variables"].clone())
        .collect();
    assert_eq!(
        sent[0],
        json!({ "mediaId": 5, "status": "REPEATING", "progress": 4 })
    );
    assert_eq!(
        sent[1],
        json!({ "mediaId": 5, "status": "CURRENT", "progress": 4, "scoreRaw": 80, "repeat": 3 })
    );
    assert_eq!(sent[2]["scoreRaw"], 0);
    // What comes back is the entry as AniList has it, not what was sent.
    assert_eq!(
        (kept.score, kept.details.rewatches, kept.status),
        (Some(90), Some(2), LibraryStatus::Rewatching)
    );
    assert_eq!(kept.entry_id.as_deref(), Some("11"));
}

#[tokio::test]
async fn t3_myanimelist_is_sent_no_score_and_no_count_that_are_to_stay() {
    let server = MockServer::start().await;
    let saved = json!({
        "status": "watching", "score": 9, "num_episodes_watched": 4,
        "is_rewatching": true, "num_times_rewatched": 2, "updated_at": "2026-12-01T10:00:00+00:00"
    });
    Mock::given(method("PUT"))
        .and(path("/anime/110/my_list_status"))
        .respond_with(ResponseTemplate::new(200).set_body_json(saved))
        .mount(&server)
        .await;
    let client = mal(&server);
    let account = account(TrackerKind::Mal);

    let kept = client
        .upsert(
            &account,
            "110",
            &patch(Change::Keep, None, LibraryStatus::Rewatching),
        )
        .await
        .unwrap();
    client
        .upsert(
            &account,
            "110",
            &patch(Change::Set(Some(80)), Some(3), LibraryStatus::Watching),
        )
        .await
        .unwrap();

    let sent = bodies(&server).await;
    assert_eq!(
        sent[0],
        "status=watching&is_rewatching=true&num_watched_episodes=4"
    );
    assert_eq!(
        sent[1],
        "status=watching&is_rewatching=false&num_watched_episodes=4&score=8&num_times_rewatched=3"
    );
    // What comes back is the entry as MyAnimeList has it, not what was sent.
    assert_eq!(
        (kept.score, kept.details.rewatches, kept.status),
        (Some(90), Some(2), LibraryStatus::Rewatching)
    );
}

#[tokio::test]
async fn t10_anilist_reads_one_entry_and_none_where_the_list_has_none() {
    let found = MockServer::start().await;
    let entry = json!({ "data": { "MediaList": {
        "id": 11, "mediaId": 5, "status": "CURRENT", "progress": 3,
        "score": 0, "repeat": 1, "updatedAt": 700, "media": { "idMal": 105 }
    }}});
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(entry))
        .mount(&found)
        .await;
    let missing = MockServer::start().await;
    let not_found = json!({
        "data": { "MediaList": null },
        "errors": [{ "message": "Not Found.", "status": 404 }]
    });
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(404).set_body_json(not_found))
        .mount(&missing)
        .await;
    let account = account(TrackerKind::Anilist);

    let read = anilist(&found).fetch_entry(&account, "5").await.unwrap();
    let none = anilist(&missing).fetch_entry(&account, "5").await.unwrap();

    let read = read.unwrap();
    assert_eq!(
        (
            read.anilist_id,
            read.progress,
            read.score,
            read.details.rewatches
        ),
        (Some(AnilistId(5)), 3, None, Some(1))
    );
    assert_eq!(none, None);
    let asked: Value = serde_json::from_str(&bodies(&found).await[0]).unwrap();
    assert_eq!(asked["variables"], json!({ "userId": 42, "mediaId": 5 }));
}

#[tokio::test]
async fn t10_myanimelist_reads_one_entry_and_none_where_the_list_has_none() {
    let server = MockServer::start().await;
    let listed = json!({ "id": 110, "title": "Tou no Hi", "my_list_status": {
        "status": "on_hold", "score": 7, "num_episodes_watched": 3, "is_rewatching": false
    }});
    Mock::given(method("GET"))
        .and(path("/anime/110"))
        .respond_with(ResponseTemplate::new(200).set_body_json(listed))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/anime/111"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "id": 111, "title": "Tou no Yoru" })),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/anime/112"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    let client = mal(&server);
    let account = account(TrackerKind::Mal);

    let read = client.fetch_entry(&account, "110").await.unwrap().unwrap();
    let unlisted = client.fetch_entry(&account, "111").await.unwrap();
    let unknown = client.fetch_entry(&account, "112").await.unwrap();

    assert_eq!(
        (
            read.status,
            read.progress,
            read.score,
            read.details.rewatches
        ),
        (LibraryStatus::Paused, 3, Some(70), None)
    );
    assert_eq!((unlisted, unknown), (None, None));
}

#[tokio::test]
async fn t1_a_myanimelist_list_of_two_pages_that_matches_the_list_here_writes_nothing() {
    let server = MockServer::start().await;
    let first = json!({
        "data": [{ "node": { "id": 110 }, "list_status": {
            "status": "watching", "score": 0, "num_episodes_watched": 3, "is_rewatching": false
        }}],
        "paging": { "next": format!("{}/page-2", server.uri()) }
    });
    let second = json!({
        "data": [{ "node": { "id": 120 }, "list_status": {
            "status": "completed", "score": 0, "num_episodes_watched": 12, "is_rewatching": false
        }}],
        "paging": {}
    });
    Mock::given(method("GET"))
        .and(path("/users/@me/animelist"))
        .respond_with(ResponseTemplate::new(200).set_body_json(first))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/page-2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(second))
        .mount(&server)
        .await;
    let (_folder, db) = database(&[TrackerKind::Mal]).await;
    know_show(&db, 10, 110).await;
    know_show(&db, 20, 120).await;
    keep(&db, 10, LibraryStatus::Watching, 3, 200).await;
    keep(&db, 20, LibraryStatus::Completed, 12, 200).await;
    // MyAnimeList has no dates.
    for id in [10, 20] {
        let undated = LibraryPatch {
            started_on: Some(None),
            ..LibraryPatch::default()
        };
        change(&db, id, undated, 200).await;
    }
    let mut had = Vec::new();
    for id in [10, 20] {
        had.push((id, db.library_entry(AnilistId(id)).await.unwrap()));
    }
    let lookup = FakeLookup::default();

    let client = mal(&server);
    let report = Desk::new(&db, &client, &lookup).sync(Pull::Whole).await;
    let report = report.unwrap();

    assert_eq!(
        report,
        SyncReport {
            tracker: Some(TrackerKind::Mal),
            ..SyncReport::default()
        }
    );
    assert!(lookup.asked().is_empty());
    let requests = server.received_requests().await.unwrap();
    let methods: Vec<_> = requests
        .iter()
        .map(|request| request.method.to_string())
        .collect();
    assert_eq!(methods, ["GET", "GET"]);
    for (id, had) in had {
        let entry = db.library_entry(AnilistId(id)).await.unwrap();
        assert_eq!(entry, had);
    }
}

/// An entry of AniList's list as its API gives it.
fn listed(id: u32, progress: u32, updated_at: i64) -> Value {
    json!({
        "id": 9000 + id, "mediaId": id, "status": "CURRENT", "progress": progress,
        "score": 0, "repeat": 0, "updatedAt": updated_at, "media": { "idMal": null }
    })
}

#[tokio::test]
async fn anilist_is_read_from_the_newest_change_back_to_the_last_one_known() {
    let server = MockServer::start().await;
    let page = |entries: Vec<Value>, more: bool| {
        ResponseTemplate::new(200).set_body_json(json!({ "data": { "Page": {
            "pageInfo": { "hasNextPage": more }, "mediaList": entries
        } } }))
    };
    for (number, answer) in [
        (1, page(vec![listed(5, 3, 900), listed(6, 1, 800)], true)),
        // The known one comes again: it is not told apart from another of the same second.
        (2, page(vec![listed(7, 2, 700), listed(8, 1, 600)], true)),
    ] {
        Mock::given(method("POST"))
            .and(body_string_contains(format!("\"page\":{number}")))
            .respond_with(answer)
            .mount(&server)
            .await;
    }

    let changes = anilist(&server)
        .fetch_changes(&account(TrackerKind::Anilist), 700)
        .await
        .unwrap();

    let ids: Vec<_> = changes
        .entries
        .iter()
        .map(|entry| entry.media_id.as_str())
        .collect();
    assert_eq!(ids, ["5", "6", "7"]);
    let bodies = bodies(&server).await;
    assert_eq!(bodies.len(), 2);
    assert!(bodies[0].contains("UPDATED_TIME_DESC"));
}

#[tokio::test]
async fn myanimelist_is_read_from_the_newest_change_back_to_the_last_one_known() {
    let server = MockServer::start().await;
    let item = |id: u32, updated_at: &str| {
        json!({ "node": { "id": id }, "list_status": {
            "status": "watching", "score": 0, "num_episodes_watched": 3, "is_rewatching": false,
            "updated_at": updated_at
        } })
    };
    let page = json!({
        "data": [
            item(110, "2026-01-02T00:00:00+00:00"),
            item(120, "2026-01-01T09:00:00+09:00"),
            item(130, "2025-12-31T23:59:59+00:00"),
        ],
        "paging": { "next": format!("{}/page-2", server.uri()) }
    });
    Mock::given(method("GET"))
        .and(path("/users/@me/animelist"))
        .and(query_param("sort", "list_updated_at"))
        .respond_with(ResponseTemplate::new(200).set_body_json(page))
        .mount(&server)
        .await;
    // Midnight of the first of January 2026, UTC.
    let since = 1_767_225_600;

    let changes = mal(&server)
        .fetch_changes(&account(TrackerKind::Mal), since)
        .await
        .unwrap();

    let read: Vec<_> = changes
        .entries
        .iter()
        .map(|entry| (entry.media_id.as_str(), entry.updated_at))
        .collect();
    assert_eq!(read, [("110", Some(since + 86_400)), ("120", Some(since))]);
    // The second page would have nothing new.
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_429_in_mid_sync_holds_it_and_then_it_goes_on_where_it_was() {
    let _still = StillClock::new();
    let server = MockServer::start().await;
    let list = json!({ "data": { "MediaListCollection": { "lists": [] } } });
    Mock::given(body_string_contains("MediaListCollection"))
        .respond_with(ResponseTemplate::new(200).set_body_json(list))
        .mount(&server)
        .await;
    // The second of three pushes is one too many.
    let refusal = ResponseTemplate::new(429).insert_header("retry-after", "30");
    Mock::given(body_string_contains("\"mediaId\":6"))
        .respond_with(refusal)
        .up_to_n_times(1)
        .mount(&server)
        .await;
    for id in [5, 6, 7] {
        let saved = json!({ "data": { "SaveMediaListEntry": listed(id, 2, 900) } });
        Mock::given(body_string_contains(format!("\"mediaId\":{id}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(saved))
            .mount(&server)
            .await;
    }
    let (_folder, db) = database(&[TrackerKind::Anilist]).await;
    for id in [5, 6, 7] {
        keep(&db, id, LibraryStatus::Watching, 2, 200).await;
    }
    let limiter = Limiter::default();
    let client = anilist_behind(&server, limiter.clone());

    let syncs = db.clone();
    let sync = tokio::spawn(async move { sync_all(&syncs, &client, true).await });
    while limiter.held_for().is_zero() && !sync.is_finished() {
        tokio::task::yield_now().await;
    }

    assert_eq!(limiter.held_for(), Duration::from_secs(30));
    // The list, the first push and the one that was refused.
    assert_eq!(bodies(&server).await.len(), 3);
    tokio::time::advance(Duration::from_millis(30_001)).await;
    assert_eq!(sync.await.unwrap().pushed, 3);
    assert_eq!(bodies(&server).await.len(), 5);
    assert!(db.outbox(TrackerKind::Anilist).await.unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_service_that_refuses_three_times_is_left_alone() {
    let _still = StillClock::new();
    let server = MockServer::start().await;
    let refusal = ResponseTemplate::new(429).insert_header("retry-after", "30");
    Mock::given(method("POST"))
        .respond_with(refusal)
        .mount(&server)
        .await;
    let limiter = Limiter::default();
    let client = anilist_behind(&server, limiter.clone());

    let call = tokio::spawn(async move { client.fetch_list(&account(TrackerKind::Anilist)).await });
    while !call.is_finished() {
        if limiter.held_for().is_zero() {
            tokio::task::yield_now().await;
        } else {
            tokio::time::advance(Duration::from_millis(30_001)).await;
        }
    }

    let refused = call.await.unwrap();
    assert!(matches!(refused, Err(TrackerError::RateLimited { .. })));
    assert_eq!(bodies(&server).await.len(), 3);
}

fn begin(tracker: &dyn Tracker, loopback: Option<&str>) -> LoginStart {
    let client = Client {
        id: "client",
        paste_id: Some("paste"),
    };
    tracker.begin_login(client, loopback).unwrap()
}

/// The parameters of an address.
fn asks(address: &str) -> Vec<(String, String)> {
    let address = url::Url::parse(address).unwrap();
    address.query_pairs().into_owned().collect()
}

fn named<'a>(pairs: &'a [(String, String)], name: &str) -> &'a str {
    let found = pairs.iter().find(|(one, _)| one == name);
    &found.unwrap().1
}

#[tokio::test]
async fn anilist_signs_in_with_a_token_that_says_when_it_ends() {
    let server = MockServer::start().await;
    let viewer = json!({ "data": { "Viewer": { "id": 42, "name": "tester" } } });
    Mock::given(path("/graphql"))
        .and(header(
            "Authorization",
            "Bearer e30.eyJleHAiOjE4MDAwMDAwMDB9.x",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(viewer))
        .mount(&server)
        .await;
    let anilist = anilist(&server);

    let login = begin(&anilist, None);
    let asked = asks(&login.authorize_url);
    assert_eq!(named(&asked, "client_id"), "client");
    assert_eq!(named(&asked, "response_type"), "token");
    assert_eq!(named(&asked, "state"), login.details.state);
    // The page to copy from is one of another client, for the same sign-in.
    let to_copy = asks(login.paste_url.as_deref().unwrap());
    assert_eq!(named(&to_copy, "client_id"), "paste");
    assert_eq!(named(&to_copy, "state"), login.details.state);

    let token = "e30.eyJleHAiOjE4MDAwMDAwMDB9.x".to_string();
    let account = anilist.finish_login(token, &login.details).await.unwrap();
    assert_eq!(account.username, "tester");
    assert_eq!(account.signed_in_until, Some(1_800_000_000));
    // A token of another form is as good.
    let refused = anilist.finish_login("odd".into(), &login.details).await;
    assert!(refused.is_err(), "the server knows only one");
}

fn token_answer(access: &str, refresh: &str, lasts: i64) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "token_type": "Bearer",
        "expires_in": lasts,
        "access_token": access,
        "refresh_token": refresh,
    }))
}

#[tokio::test]
async fn myanimelist_signs_in_with_a_code_and_the_verifier_of_the_sign_in() {
    let server = MockServer::start().await;
    Mock::given(path("/token"))
        .respond_with(token_answer("first", "again", 3600))
        .mount(&server)
        .await;
    Mock::given(path("/users/@me"))
        .and(header("Authorization", "Bearer first"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": 7, "name": "m" })))
        .mount(&server)
        .await;
    let mal = mal(&server);

    let by_link = begin(&mal, None);
    assert_eq!(by_link.details.redirect_uri, LINK_REDIRECT_URI);
    let here = "http://127.0.0.1:24873/callback";
    let login = begin(&mal, Some(here));
    let asked = asks(&login.authorize_url);
    assert_eq!(named(&asked, "redirect_uri"), here);
    assert_eq!(named(&asked, "code_challenge_method"), "plain");
    let verifier = login.details.code_verifier.clone().unwrap();
    assert_eq!(named(&asked, "code_challenge"), verifier);
    assert!((43..=128).contains(&verifier.len()));

    let account = mal
        .finish_login("c/1".into(), &login.details)
        .await
        .unwrap();

    assert_eq!(account.username, "m");
    assert_eq!(account.signed_in_until, None);
    let sent = bodies(&server).await;
    let form = asks(&format!("http://form/?{}", sent[0]));
    assert_eq!(named(&form, "grant_type"), "authorization_code");
    assert_eq!(named(&form, "code"), "c/1");
    assert_eq!(named(&form, "code_verifier"), verifier);
    assert_eq!(named(&form, "redirect_uri"), here);
}

/// A client for MyAnimeList whose token runs out in `left` seconds, of `lasts` in all.
fn mal_with(server: &MockServer, left: i64, lasts: i64) -> (MalTracker, Arc<dyn TokenStore>) {
    let tokens = MemoryTokenStore::default();
    let stored = StoredTokens {
        access_token: "old".into(),
        refresh_token: Some("once".into()),
        expires_at: Some(unix_now() + left),
        lasts_s: Some(lasts),
    };
    tokens.set(TrackerKind::Mal, &stored).unwrap();
    let tokens: Arc<dyn TokenStore> = Arc::new(tokens);
    let client = MalTracker::new(line(server, Limiter::default()), tokens.clone())
        .with_endpoints(format!("{}/token", server.uri()), server.uri());
    (client, tokens)
}

fn mal_account() -> TrackerAccount {
    TrackerAccount {
        client_id: Some("client".into()),
        ..account(TrackerKind::Mal)
    }
}

const DAY: i64 = 24 * 60 * 60;

/// A server that knows only the new token, and how often it is to be asked for one.
async fn renewing(renewals: u64) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(path("/token"))
        .and(body_string_contains("grant_type=refresh_token"))
        .and(body_string_contains("refresh_token=once"))
        .and(body_string_contains("client_id=client"))
        .respond_with(token_answer("new", "next", 30 * DAY))
        .expect(renewals)
        .mount(&server)
        .await;
    Mock::given(path("/anime/9"))
        .and(header("Authorization", "Bearer new"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": 9 })))
        .mount(&server)
        .await;
    Mock::given(path("/anime/9"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({ "error": "invalid_token" })))
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn myanimelist_renews_a_token_in_its_last_day() {
    let server = renewing(1).await;
    let (mal, tokens) = mal_with(&server, DAY - 60, 30 * DAY);

    mal.fetch_entry(&mal_account(), "9").await.unwrap();
    mal.fetch_entry(&mal_account(), "9").await.unwrap();

    let stored = tokens.get(TrackerKind::Mal).unwrap().unwrap();
    assert_eq!(stored.access_token, "new");
    assert_eq!(stored.refresh_token.as_deref(), Some("next"));
    // It was not tried with the old one first.
    assert_eq!(bodies(&server).await.len(), 3);
}

#[tokio::test]
async fn myanimelist_renews_a_token_that_is_refused_and_asks_once_more() {
    let server = renewing(1).await;
    let (mal, _) = mal_with(&server, 20 * DAY, 30 * DAY);

    mal.fetch_entry(&mal_account(), "9").await.unwrap();

    assert_eq!(bodies(&server).await.len(), 3);
}

#[tokio::test]
async fn a_token_of_an_hour_is_not_renewed_at_every_request() {
    let server = MockServer::start().await;
    Mock::given(path("/anime/9"))
        .and(header("Authorization", "Bearer old"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": 9 })))
        .mount(&server)
        .await;
    let (mal, _) = mal_with(&server, 1800, 3600);

    mal.fetch_entry(&mal_account(), "9").await.unwrap();

    assert_eq!(bodies(&server).await.len(), 1);
}

#[tokio::test]
async fn a_sign_in_that_cannot_be_renewed_has_ended() {
    let server = MockServer::start().await;
    Mock::given(path("/token"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({ "error": "invalid_grant" })))
        .mount(&server)
        .await;
    let (mal, _) = mal_with(&server, -60, 3600);

    let ended = mal.fetch_entry(&mal_account(), "9").await;

    assert!(matches!(ended, Err(TrackerError::AuthExpired(_))));
}

/// Everything an entry can say.
fn full() -> EntryDetails {
    EntryDetails {
        started_on: Some("2026-01-05".into()),
        finished_on: Some("2026-02-07".into()),
        rewatches: Some(2),
        notes: Some("Again in winter".into()),
        private: Some(true),
        hidden_from_status_lists: Some(true),
        priority: Some(2),
        tags: Some(vec!["cosy".into(), "with Jo".into()]),
        collections: Some(vec!["Winter".into()]),
        advanced_scores: None,
    }
}

#[tokio::test]
async fn anilist_is_sent_and_read_every_field_it_has() {
    let server = MockServer::start().await;
    let entry = json!({
        "id": 11, "mediaId": 5, "status": "REPEATING", "progress": 4, "score": 90, "repeat": 2,
        "startedAt": { "year": 2026, "month": 1, "day": 5 },
        "completedAt": { "year": 2026, "month": 2, "day": 7 },
        "notes": "Again in winter", "private": true, "hiddenFromStatusLists": true,
        "priority": 200, "customLists": { "Summer": false, "Winter": true },
        "advancedScores": { "Story": 8.5, "Sound": 0 }, "updatedAt": 700
    });
    let bare = json!({
        "id": 12, "mediaId": 6, "status": "CURRENT", "progress": 4, "score": 0, "repeat": 0,
        "startedAt": { "year": 2019, "month": 3, "day": null },
        "completedAt": { "year": null, "month": null, "day": null },
        "notes": null, "private": false, "hiddenFromStatusLists": false,
        "priority": null, "customLists": null, "advancedScores": {}, "updatedAt": 700
    });
    let saved = json!({ "data": { "SaveMediaListEntry": entry } });
    Mock::given(body_string_contains("SaveMediaListEntry"))
        .respond_with(ResponseTemplate::new(200).set_body_json(saved))
        .mount(&server)
        .await;
    let list = json!({ "data": {
        "Viewer": { "mediaListOptions": {
            "scoreFormat": "POINT_5", "animeList": { "customLists": ["Summer", "Winter"] }
        } },
        "MediaListCollection": { "lists": [{ "entries": [bare] }] }
    } });
    Mock::given(body_string_contains("MediaListCollection"))
        .respond_with(ResponseTemplate::new(200).set_body_json(list))
        .mount(&server)
        .await;
    let client = anilist(&server);
    let account = account(TrackerKind::Anilist);
    let send = async |details| {
        let patch = EntryPatch {
            details,
            ..patch(Change::Keep, None, LibraryStatus::Rewatching)
        };
        client.upsert(&account, "5", &patch).await.unwrap()
    };

    let on_anilist = EntryDetails {
        tags: None,
        ..full()
    };
    let saved = send(on_anilist.clone()).await;
    send(EntryDetails {
        started_on: Some(String::new()),
        ..EntryDetails::default()
    })
    .await;
    let list = client.fetch_list(&account).await.unwrap();

    let sent: Vec<Value> = bodies(&server)
        .await
        .iter()
        .map(|body| serde_json::from_str::<Value>(body).unwrap()["variables"].clone())
        .collect();
    assert_eq!(
        sent[0],
        json!({
            "mediaId": 5, "status": "REPEATING", "progress": 4, "repeat": 2,
            "startedAt": { "year": 2026, "month": 1, "day": 5 },
            "completedAt": { "year": 2026, "month": 2, "day": 7 },
            "notes": "Again in winter", "private": true, "hiddenFromStatusLists": true,
            "priority": 2, "customLists": ["Winter"]
        })
    );
    let nothing = json!({ "year": null, "month": null, "day": null });
    assert_eq!(sent[1]["startedAt"], nothing);
    let parts = [("Story".to_owned(), 8.5)].into();
    assert_eq!(
        saved.details,
        EntryDetails {
            advanced_scores: Some(parts),
            ..on_anilist
        }
    );
    let said = &list.entries[0].details;
    // Half a date is left alone.
    assert_eq!(
        (said.started_on.clone(), said.finished_on.clone()),
        (None, Some(String::new()))
    );
    assert_eq!((said.notes.as_deref(), said.priority), (Some(""), Some(0)));
    assert_eq!(said.collections, Some(Vec::new()));
    let options = list.options.unwrap();
    assert_eq!(options.look.score_format, Some(ScoreFormat::Stars));
    assert_eq!(options.custom_lists, ["Summer", "Winter"]);
}

#[tokio::test]
async fn myanimelist_is_sent_and_read_every_field_it_has() {
    let server = MockServer::start().await;
    let entry = json!({
        "status": "completed", "score": 9, "num_episodes_watched": 4, "is_rewatching": true,
        "start_date": "2026-01-05", "finish_date": "2026-02-07", "num_times_rewatched": 2,
        "priority": 2, "tags": ["with Jo", "cosy"], "comments": "Again in winter"
    });
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&entry))
        .mount(&server)
        .await;
    let list = json!({ "data": [
        { "node": { "id": 110 }, "list_status": entry },
        { "node": { "id": 120 }, "list_status": {
            "status": "watching", "score": 0, "num_episodes_watched": 1, "is_rewatching": false,
            "start_date": "2019-03", "comments": "", "tags": [], "priority": 0
        } },
    ] });
    Mock::given(method("GET"))
        .and(path("/users/@me/animelist"))
        .respond_with(ResponseTemplate::new(200).set_body_json(list))
        .mount(&server)
        .await;
    let client = mal(&server);
    let account = account(TrackerKind::Mal);
    let on_mal = EntryDetails {
        private: None,
        hidden_from_status_lists: None,
        collections: None,
        ..full()
    };

    let patch = EntryPatch {
        details: on_mal.clone(),
        ..patch(Change::Keep, None, LibraryStatus::Rewatching)
    };
    let saved = client.upsert(&account, "110", &patch).await.unwrap();
    let list = client.fetch_list(&account).await.unwrap().entries;

    assert_eq!(
        bodies(&server).await[0],
        "status=watching&is_rewatching=true&num_watched_episodes=4&start_date=2026-01-05\
         &finish_date=2026-02-07&num_times_rewatched=2&comments=Again+in+winter&priority=2\
         &tags=cosy%2Cwith+Jo"
    );
    assert_eq!(
        (saved.status, saved.details),
        (LibraryStatus::Rewatching, on_mal.clone())
    );
    assert_eq!(list[0].details, on_mal);
    let bare = &list[1].details;
    // Half a date is left alone.
    assert_eq!(
        (&bare.started_on, &bare.finished_on),
        (&None, &Some(String::new()))
    );
    let asked = &server.received_requests().await.unwrap()[1];
    let fields = asked.url.query_pairs().find(|(name, _)| name == "fields");
    assert_eq!(
        fields.unwrap().1,
        "list_status{start_date,finish_date,num_times_rewatched,priority,tags,comments}"
    );
}

#[tokio::test]
async fn a_custom_list_is_added_beside_those_that_anilist_has() {
    let server = MockServer::start().await;
    let user = |lists: Value| {
        json!({ "id": 42, "name": "tester", "mediaListOptions": {
            "scoreFormat": "POINT_10", "animeList": { "customLists": lists }
        } })
    };
    for (query, name, answer) in [
        ("Viewer", "Viewer", user(json!(["Summer"]))),
        (
            "UpdateUser",
            "UpdateUser",
            user(json!(["Summer", "Winter"])),
        ),
        (
            "DeleteCustomList",
            "DeleteCustomList",
            json!({ "deleted": true }),
        ),
    ] {
        let answer = json!({ "data": { name: answer } });
        Mock::given(body_string_contains(query))
            .respond_with(ResponseTemplate::new(200).set_body_json(answer))
            .mount(&server)
            .await;
    }
    let client = anilist(&server);
    let account = account(TrackerKind::Anilist);

    let lists = client
        .add_custom_lists(&account, &["Winter".into()])
        .await
        .unwrap();
    client.delete_custom_list(&account, "Summer").await.unwrap();

    assert_eq!(lists, ["Summer", "Winter"]);
    let sent: Vec<Value> = bodies(&server)
        .await
        .iter()
        .map(|body| serde_json::from_str::<Value>(body).unwrap()["variables"].clone())
        .collect();
    assert_eq!(sent[1], json!({ "names": ["Summer", "Winter"] }));
    assert_eq!(sent[2], json!({ "name": "Summer" }));
}
