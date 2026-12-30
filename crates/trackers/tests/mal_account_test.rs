// SPDX-License-Identifier: GPL-3.0-or-later

//! What a MyAnimeList account adds beside its list: its numbers, what it is suggested and what
//! its users think of a show.

#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use moonreel_common::http::{Connection, HttpClient};
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_common::limiter::Limiter;
use moonreel_storage::{Database, LibraryStatus, TrackerKind};
use moonreel_trackers::mal::MalTracker;
use moonreel_trackers::mal_account::{MalAccount, MalNumbers};
use moonreel_trackers::secrets::{MemoryTokenStore, StoredTokens, TokenStore};
use moonreel_trackers::{Line, TrackerError};
use serde_json::{Value, json};
use tempfile::TempDir;
use wiremock::matchers::{any, header, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{FakeLookup, database, keep, know_show};

const MAL: TrackerKind = TrackerKind::Mal;
const HOUR: i64 = 60 * 60;

struct World {
    _folder: TempDir,
    server: MockServer,
    database: Database,
    lookup: Arc<FakeLookup>,
    now: Arc<AtomicI64>,
    account: MalAccount,
}

impl World {
    async fn new(accounts: &[TrackerKind]) -> Self {
        let server = MockServer::start().await;
        let (folder, database) = database(accounts).await;
        let tokens = MemoryTokenStore::default();
        let stored = StoredTokens {
            access_token: "token".into(),
            refresh_token: None,
            expires_at: None,
            lasts_s: None,
        };
        tokens.set(MAL, &stored).unwrap();
        let http = HttpClient::for_tests(&server.address().to_string()).unwrap();
        let line = Line::new(Connection::new(Some(http)), Limiter::default());
        let client = MalTracker::new(line, Arc::new(tokens))
            .with_endpoints(format!("{}/token", server.uri()), server.uri());
        let lookup = Arc::new(FakeLookup::knowing(&[(20, 200), (30, 300)]));
        let now = Arc::new(AtomicI64::new(1_000_000));
        let clock = now.clone();
        let account = MalAccount::new(
            Arc::new(client),
            lookup.clone(),
            database.clone(),
            Box::new(move || clock.load(Ordering::Relaxed)),
        );
        Self {
            _folder: folder,
            server,
            database,
            lookup,
            now,
            account,
        }
    }

    async fn answers(&self, at: &str, answer: Value) {
        Mock::given(path(at))
            .and(header("authorization", "Bearer token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(answer))
            .mount(&self.server)
            .await;
    }

    async fn fails_from_now_on(&self, status: u16) {
        self.server.reset().await;
        Mock::given(any())
            .respond_with(ResponseTemplate::new(status))
            .mount(&self.server)
            .await;
    }

    fn later(&self, seconds: i64) {
        self.now.fetch_add(seconds, Ordering::Relaxed);
    }

    async fn asked(&self) -> usize {
        self.server.received_requests().await.unwrap().len()
    }
}

#[tokio::test]
async fn the_numbers_of_an_account_stay_for_an_hour() {
    let world = World::new(&[MAL]).await;
    Mock::given(path("/users/@me"))
        .and(query_param("fields", "anime_statistics"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 7,
            "name": "someone",
            "anime_statistics": {
                "num_items": 120, "num_items_completed": 90, "num_items_plan_to_watch": 20,
                "num_episodes": 1500, "num_days": 25.4, "mean_score": 7.61,
            },
        })))
        .mount(&world.server)
        .await;

    let profile = world.account.profile().await.unwrap();
    assert_eq!(profile.name, "someone");
    assert_eq!(
        (profile.shows, profile.completed, profile.planned),
        (120, 90, 20)
    );
    assert_eq!((profile.days, profile.mean_score), (25.4, 7.61));
    // One that MyAnimeList left out.
    assert_eq!(profile.dropped, 0);
    world.later(HOUR - 1);
    world.account.profile().await.unwrap();
    assert_eq!(world.asked().await, 1);

    // An old answer is better than none.
    world.later(1);
    world.fails_from_now_on(500).await;
    assert_eq!(world.account.profile().await.unwrap(), profile);
    assert_eq!(world.asked().await, 1);
}

#[tokio::test]
async fn suggestions_are_matched_in_one_go_and_keep_their_order() {
    let world = World::new(&[MAL]).await;
    know_show(&world.database, 100, 10).await;
    let nodes = [30, 10, 99, 20].map(|id| json!({ "node": { "id": id, "title": "" } }));
    world
        .answers("/anime/suggestions", json!({ "data": nodes, "paging": {} }))
        .await;

    assert!(world.account.refresh_suggestions().await.unwrap());
    // AniList has nothing for 99, and is not asked for the one that is known.
    assert_eq!(world.lookup.asked(), [[30, 99, 20].map(MalId)]);
    let suggested = || async { world.database.suggested_shows().await.unwrap() };
    assert_eq!(suggested().await, [300, 100, 200].map(AnilistId));

    // One that is on a list by now is no suggestion.
    keep(&world.database, 100, LibraryStatus::Planning, 0, 60).await;
    assert_eq!(suggested().await, [300, 200].map(AnilistId));

    world.later(6 * HOUR - 1);
    assert!(!world.account.refresh_suggestions().await.unwrap());
    world.later(1);
    assert!(world.account.refresh_suggestions().await.unwrap());
    assert_eq!(world.asked().await, 2);
}

#[tokio::test]
async fn without_an_account_nobody_is_asked() {
    let world = World::new(&[]).await;
    assert!(!world.account.refresh_suggestions().await.unwrap());
    let profile = world.account.profile().await;
    assert!(matches!(profile, Err(TrackerError::AuthExpired(_))));
    assert_eq!(world.asked().await, 0);
}

#[tokio::test]
async fn what_is_thought_of_a_show_stays_for_a_week() {
    let world = World::new(&[MAL]).await;
    know_show(&world.database, 100, 10).await;
    world
        .answers(
            "/anime/10",
            json!({ "id": 10, "mean": 8.75, "popularity": 40, "num_list_users": 900_000 }),
        )
        .await;

    let numbers = world.account.show(AnilistId(100)).await.unwrap();
    let expected = MalNumbers {
        mal_id: MalId(10),
        mean: Some(8.75),
        rank: None,
        popularity: Some(40),
        listed: Some(900_000),
        scored: None,
    };
    assert_eq!(numbers, Some(expected));
    world.later(7 * 24 * HOUR - 1);
    world.account.show(AnilistId(100)).await.unwrap();
    assert_eq!(world.asked().await, 1);

    // It is not there any more.
    world.later(1);
    world.fails_from_now_on(404).await;
    assert_eq!(world.account.show(AnilistId(100)).await.unwrap(), None);
    // This one never was.
    assert_eq!(world.account.show(AnilistId(5)).await.unwrap(), None);
    assert_eq!(world.asked().await, 1);
}
