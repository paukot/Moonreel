// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

//! What the two clients send and read, against a local mock server.

mod common;

use std::sync::Arc;
use std::time::Duration;

use moonreel_common::http::{Connection, HttpClient};
use moonreel_common::ids::AnilistId;
use moonreel_common::limiter::Limiter;
use moonreel_storage::{LibraryStatus, TrackerKind};
use moonreel_trackers::anilist::AnilistTracker;
use moonreel_trackers::mal::MalTracker;
use moonreel_trackers::secrets::{MemoryTokenStore, StoredTokens, TokenStore};
use moonreel_trackers::{Change, EntryPatch, Line, SyncReport, Tracker, TrackerError};
use serde_json::{Value, json};
use wiremock::matchers::{body_string_contains, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{Desk, FakeLookup, StillClock, account, database, keep, know_show, sync_all};
use moonreel_trackers::orchestrator::Pull;

fn signed_in(tracker: TrackerKind) -> Arc<dyn TokenStore> {
    let tokens = MemoryTokenStore::default();
    let stored = StoredTokens {
        access_token: "token".into(),
        refresh_token: None,
        expires_at: None,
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

fn patch(score: Change<Option<u8>>, rewatches: Change<u32>, rewatching: bool) -> EntryPatch {
    EntryPatch {
        status: LibraryStatus::Watching,
        progress: 4,
        score,
        started_on: None,
        finished_on: None,
        rewatches,
        rewatching,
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
        .upsert(&account, "5", &patch(Change::Keep, Change::Keep, true))
        .await
        .unwrap();
    client
        .upsert(
            &account,
            "5",
            &patch(Change::Set(Some(80)), Change::Set(3), false),
        )
        .await
        .unwrap();
    client
        .upsert(
            &account,
            "5",
            &patch(Change::Set(None), Change::Keep, false),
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
        (kept.score, kept.rewatches, kept.rewatching),
        (Some(90), Some(2), true)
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
        .upsert(&account, "110", &patch(Change::Keep, Change::Keep, true))
        .await
        .unwrap();
    client
        .upsert(
            &account,
            "110",
            &patch(Change::Set(Some(80)), Change::Set(3), false),
        )
        .await
        .unwrap();

    let sent = bodies(&server).await;
    assert_eq!(sent[0], "status=watching&num_watched_episodes=4");
    assert_eq!(
        sent[1],
        "status=watching&num_watched_episodes=4&score=8&num_times_rewatched=3"
    );
    // What comes back is the entry as MyAnimeList has it, not what was sent.
    assert_eq!(
        (kept.score, kept.rewatches, kept.rewatching),
        (Some(90), Some(2), true)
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
        (read.anilist_id, read.progress, read.score, read.rewatches),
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
        (read.status, read.progress, read.score, read.rewatches),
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
    for (id, progress) in [(10, 3), (20, 12)] {
        let entry = db.library_entry(AnilistId(id)).await.unwrap().unwrap();
        assert_eq!((entry.progress, entry.updated_at), (progress, 200));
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
