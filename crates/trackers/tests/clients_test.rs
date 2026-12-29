// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

//! What the two clients send and read, against a local mock server.

mod common;

use std::sync::Arc;

use moonreel_common::http::HttpClient;
use moonreel_common::ids::AnilistId;
use moonreel_storage::{LibraryStatus, TrackerKind};
use moonreel_trackers::anilist::AnilistTracker;
use moonreel_trackers::mal::MalTracker;
use moonreel_trackers::orchestrator::sync_tracker;
use moonreel_trackers::secrets::{MemoryTokenStore, StoredTokens, TokenStore};
use moonreel_trackers::{Change, EntryPatch, SyncReport, Tracker};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{FakeLookup, account, database, keep, know_show, rules};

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

fn anilist(server: &MockServer) -> AnilistTracker {
    let http = HttpClient::for_tests(&server.address().to_string()).unwrap();
    AnilistTracker::new(http, signed_in(TrackerKind::Anilist))
        .with_endpoint(format!("{}/graphql", server.uri()))
}

fn mal(server: &MockServer) -> MalTracker {
    let http = HttpClient::for_tests(&server.address().to_string()).unwrap();
    MalTracker::new(http, signed_in(TrackerKind::Mal))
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

    let report = sync_tracker(&db, &mal(&server), &lookup, TrackerKind::Mal, rules(), true)
        .await
        .unwrap();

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
