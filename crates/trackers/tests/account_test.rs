// SPDX-License-Identifier: GPL-3.0-or-later

//! What an AniList account holds beside its list: what is asked, what is sent, and how long an
//! answer stays.

#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use moonreel_common::http::{Connection, HttpClient};
use moonreel_common::ids::AnilistId;
use moonreel_common::limiter::Limiter;
use moonreel_storage::{Database, FavouriteKind, LibraryStatus, TrackerKind};
use moonreel_trackers::account::{
    ActivityKind, ActivityLikes, AnilistAccount, AnilistNews, FollowedEntry, RecommendationVote,
    Vote,
};
use moonreel_trackers::anilist::AnilistTracker;
use moonreel_trackers::secrets::{MemoryTokenStore, StoredTokens, TokenStore};
use moonreel_trackers::{Line, TrackerError};
use serde_json::{Value, json};
use tempfile::TempDir;
use wiremock::matchers::{body_string_contains, header};
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::database;

const ANILIST: TrackerKind = TrackerKind::Anilist;
const HOUR: i64 = 60 * 60;

struct World {
    _folder: TempDir,
    server: MockServer,
    database: Database,
    now: Arc<AtomicI64>,
    account: AnilistAccount,
}

impl World {
    async fn new() -> Self {
        let server = MockServer::start().await;
        let (folder, database) = database(&[ANILIST]).await;
        let tokens = MemoryTokenStore::default();
        let stored = StoredTokens {
            access_token: "token".into(),
            refresh_token: None,
            expires_at: None,
            lasts_s: None,
        };
        tokens.set(ANILIST, &stored).unwrap();
        let http = HttpClient::for_tests(&server.address().to_string()).unwrap();
        let line = Line::new(Connection::new(Some(http)), Limiter::default());
        let client = AnilistTracker::new(line, Arc::new(tokens)).with_endpoint(server.uri());
        let now = Arc::new(AtomicI64::new(1_000_000));
        let clock = now.clone();
        let account = AnilistAccount::new(
            Arc::new(client),
            database.clone(),
            Box::new(move || clock.load(Ordering::Relaxed)),
        );
        Self {
            _folder: folder,
            server,
            database,
            now,
            account,
        }
    }

    /// To every request that has this in it.
    async fn answers(&self, asked: &str, data: Value) {
        Mock::given(body_string_contains(asked))
            .and(header("authorization", "Bearer token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": data })))
            .mount(&self.server)
            .await;
    }

    async fn fails_from_now_on(&self) {
        self.server.reset().await;
        Mock::given(wiremock::matchers::any())
            .respond_with(ResponseTemplate::new(500))
            .mount(&self.server)
            .await;
    }

    fn later(&self, seconds: i64) {
        self.now.fetch_add(seconds, Ordering::Relaxed);
    }

    async fn sent(&self) -> Vec<Value> {
        let requests = self.server.received_requests().await.unwrap();
        requests
            .iter()
            .map(|request| serde_json::from_slice(&request.body).unwrap())
            .collect()
    }

    async fn favourites(&self) -> Vec<(FavouriteKind, u32, String)> {
        let all = self.database.favourites().await.unwrap();
        all.into_iter()
            .map(|one| (one.kind, one.id, one.name))
            .collect()
    }
}

fn part(count: u32, name: &str, of: Value) -> Value {
    json!({ "count": count, "meanScore": 81.5, "minutesWatched": count * 240, name: of })
}

fn profile() -> Value {
    json!({ "Viewer": {
        "name": "lantern", "siteUrl": "https://anilist.co/user/lantern", "bannerImage": null,
        "avatar": { "large": "https://s4.anilist.co/a.png" }, "createdAt": 1_500_000_000,
        "statistics": { "anime": {
            "count": 120, "meanScore": 74.2, "minutesWatched": 30_000, "episodesWatched": 1400,
            "formats": [part(90, "format", json!("TV"))],
            "statuses": [part(100, "status", json!("COMPLETED"))],
            "scores": [part(8, "score", json!(80))],
            "lengths": [part(40, "length", json!("7-16")), part(2, "length", Value::Null)],
            "releaseYears": [part(9, "releaseYear", json!(2024))],
            "genres": [part(70, "genre", json!("Drama"))],
            "tags": [
                part(9, "tag", json!({ "name": "Iyashikei", "isAdult": false })),
                part(1, "tag", json!({ "name": "Hidden", "isAdult": true }))
            ],
            "studios": [part(12, "studio", json!({ "id": 21, "name": "Harbour" }))],
            "voiceActors": [part(5, "voiceActor", json!({ "id": 7, "name": { "full": "A. Voice" } }))],
            "staff": null
        } }
    } })
}

#[tokio::test]
async fn the_profile_is_asked_for_once_an_hour_and_kept_when_that_fails() {
    let world = World::new().await;
    world.answers("statistics", profile()).await;

    let first = world.account.profile().await.unwrap();

    assert_eq!(
        (first.shows, first.episodes, first.minutes),
        (120, 1400, 30_000)
    );
    // What has no name and what is for adults is left out.
    assert_eq!(first.lengths.len(), 1);
    let tags: Vec<_> = first.tags.iter().map(|tag| tag.name.as_str()).collect();
    assert_eq!(tags, ["Iyashikei"]);
    assert_eq!(
        (first.studios[0].id, first.voices[0].id),
        (Some(21), Some(7))
    );
    assert_eq!(first.voices[0].name, "A. Voice");
    assert_eq!(
        (first.scores[0].name.as_str(), first.scores[0].shows),
        ("80", 8)
    );
    assert!(first.staff.is_empty());

    world.later(HOUR - 1);
    world.account.profile().await.unwrap();
    assert_eq!(world.sent().await.len(), 1);
    world.later(1);
    world.account.profile().await.unwrap();
    assert_eq!(world.sent().await.len(), 2);

    world.later(HOUR);
    world.fails_from_now_on().await;
    assert_eq!(world.account.profile().await.unwrap(), first);
}

#[tokio::test]
async fn what_was_kept_of_an_account_goes_with_it() {
    let world = World::new().await;
    world.answers("statistics", profile()).await;
    world.account.profile().await.unwrap();
    let nodes = json!([{ "id": 21, "name": "Harbour" }]);
    let all = json!({ "favourites": { "studios": { "pageInfo": null, "nodes": nodes } } });
    world
        .answers("favourites {", json!({ "Viewer": all }))
        .await;
    assert!(world.account.refresh_favourites().await.unwrap());
    assert_eq!(world.favourites().await.len(), 1);

    world
        .database
        .tracker_account_delete(ANILIST)
        .await
        .unwrap();

    assert!(world.favourites().await.is_empty());
    assert!(!world.account.refresh_favourites().await.unwrap());
    let asked = world.sent().await.len();
    world.account.profile().await.unwrap();
    assert_eq!(world.sent().await.len(), asked + 1);
}

#[tokio::test]
async fn all_favourites_are_copied_page_after_page_once_an_hour() {
    let world = World::new().await;
    let page = |more: bool, id: u32| {
        let info = json!({ "hasNextPage": more });
        let person = |id: u32| {
            let name = format!("Person {id}");
            json!({ "id": id, "name": { "full": name }, "image": { "medium": "https://s4.anilist.co/p.png" } })
        };
        json!({ "Viewer": { "favourites": {
            "anime": { "pageInfo": info, "nodes": [
                { "id": id, "isAdult": false, "title": { "romaji": format!("Show {id}") } },
                { "id": id + 100, "isAdult": true, "title": { "romaji": "Hidden" } }
            ] },
            "characters": { "pageInfo": { "hasNextPage": false }, "nodes": [person(id)] },
            "staff": { "pageInfo": { "hasNextPage": false }, "nodes": [] },
            "studios": null
        } } })
    };
    world.answers("\"page\":1", page(true, 2)).await;
    world.answers("\"page\":2", page(false, 1)).await;

    assert!(world.account.refresh_favourites().await.unwrap());
    assert!(!world.account.refresh_favourites().await.unwrap());

    assert_eq!(world.sent().await.len(), 2);
    let shows = world.database.favourite_shows().await.unwrap();
    // In the order the user gave them.
    assert_eq!(shows, [AnilistId(2), AnilistId(1)]);
    assert_eq!(world.favourites().await.len(), 4);
    // They are to be described like the shows of the lists.
    let wanted = world.database.shows_to_fetch().await.unwrap();
    assert_eq!(wanted, [AnilistId(1), AnilistId(2)]);
}

#[tokio::test]
async fn a_favourite_is_turned_round_only_where_it_is_another_way_there() {
    let world = World::new().await;
    let studio = json!({ "id": 21, "name": "Harbour", "isFavourite": true });
    world
        .answers("item: Studio(", json!({ "item": studio }))
        .await;
    let person = json!({ "id": 7, "name": { "full": "A. Voice" }, "isFavourite": false });
    world
        .answers("item: Staff(", json!({ "item": person }))
        .await;
    world
        .answers("ToggleFavourite", json!({ "ToggleFavourite": {} }))
        .await;

    let account = &world.account;
    account
        .set_favourite(FavouriteKind::Studio, 21, true)
        .await
        .unwrap();
    assert_eq!(world.sent().await.len(), 1);
    account
        .set_favourite(FavouriteKind::Staff, 7, true)
        .await
        .unwrap();

    let sent = world.sent().await;
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[2]["variables"], json!({ "staffId": 7 }));
    assert_eq!(
        world.favourites().await,
        [
            (FavouriteKind::Staff, 7, "A. Voice".to_owned()),
            (FavouriteKind::Studio, 21, "Harbour".to_owned())
        ]
    );
    account
        .set_favourite(FavouriteKind::Studio, 21, false)
        .await
        .unwrap();
    assert_eq!(world.favourites().await.len(), 1);
}

#[tokio::test]
async fn a_favourite_that_anilist_did_not_take_is_none_here() {
    let world = World::new().await;
    world.fails_from_now_on().await;

    let refused = world
        .account
        .set_favourite(FavouriteKind::Show, 5, true)
        .await;

    assert!(matches!(refused, Err(TrackerError::Network(_))));
    assert!(world.favourites().await.is_empty());
}

#[tokio::test]
async fn a_show_has_what_others_say_and_what_was_voted() {
    let world = World::new().await;
    let show = json!({
        "Media": { "recommendations": { "nodes": [
            { "userRating": "RATE_UP", "mediaRecommendation": { "id": 11 } },
            { "userRating": "NO_RATING", "mediaRecommendation": { "id": 12 } },
            { "userRating": "RATE_DOWN", "mediaRecommendation": null }
        ] } },
        "Page": { "mediaList": [
            { "status": "REPEATING", "progress": 4, "score": 85,
              "user": { "name": "Jo", "siteUrl": "https://anilist.co/user/jo", "avatar": null } },
            { "status": "PLANNING", "progress": 0, "score": 0, "user": { "name": "Mira" } },
            { "status": "CURRENT", "progress": 1, "score": 0, "user": null }
        ] }
    });
    world.answers("isFollowing: true", show).await;
    let saved = json!({ "SaveRecommendation": { "userRating": "RATE_DOWN" } });
    world.answers("SaveRecommendation", saved).await;
    let id = AnilistId(5);

    let found = world.account.show(id).await.unwrap();

    let followed = |name: &str, status, progress, score, page: Option<&str>| FollowedEntry {
        name: name.into(),
        page: page.map(Into::into),
        avatar_url: None,
        status,
        progress,
        score,
    };
    let page = Some("https://anilist.co/user/jo");
    assert_eq!(
        found.following,
        [
            followed("Jo", LibraryStatus::Rewatching, 4, Some(85), page),
            followed("Mira", LibraryStatus::Planning, 0, None, None)
        ]
    );
    let vote = |id, vote| RecommendationVote {
        anilist_id: AnilistId(id),
        vote,
    };
    assert_eq!(found.votes, [vote(11, Vote::Up)]);

    let account = &world.account;
    account
        .recommend(id, AnilistId(12), Vote::Down)
        .await
        .unwrap();
    account
        .recommend(id, AnilistId(11), Vote::None)
        .await
        .unwrap();

    let sent = world.sent().await;
    assert_eq!(
        sent[1]["variables"],
        json!({ "mediaId": 5, "mediaRecommendationId": 12, "rating": "RATE_DOWN" })
    );
    // What was kept knows it, and AniList is not asked again.
    let after = account.show(id).await.unwrap();
    assert_eq!(after.votes, [vote(12, Vote::Down)]);
    assert_eq!(world.sent().await.len(), 3);
}

#[tokio::test]
async fn reading_the_notifications_leaves_none_unread() {
    let world = World::new().await;
    let show =
        |adult: bool| json!({ "id": 5, "isAdult": adult, "title": { "romaji": "Lanterns" } });
    let user = json!({ "name": "Jo", "siteUrl": "https://anilist.co/user/jo" });
    let all = json!([
        { "__typename": "AiringNotification", "id": 1, "createdAt": 10, "episode": 3, "media": show(false) },
        { "__typename": "AiringNotification", "id": 2, "createdAt": 10, "episode": 3, "media": show(true) },
        { "__typename": "FollowingNotification", "id": 3, "createdAt": 9, "user": user },
        { "__typename": "ThreadCommentLikeNotification", "id": 4, "createdAt": 8, "user": user,
          "thread": { "siteUrl": "https://anilist.co/forum/thread/1" },
          "comment": { "siteUrl": "https://anilist.co/forum/thread/1/comment/2" } },
        { "__typename": "SomethingNew" },
        null
    ]);
    world
        .answers(
            "resetNotificationCount: true",
            json!({ "Page": { "notifications": all } }),
        )
        .await;
    let mut account = common::account(ANILIST);
    account.unread = 4;
    let database = &world.database;
    database.tracker_account_upsert(&account).await.unwrap();

    let notices = world.account.notifications().await.unwrap();

    assert_eq!(notices.len(), 3);
    assert!(
        matches!(&notices[0].what, AnilistNews::Aired { episode: 3, show }
        if show.title_romaji.as_deref() == Some("Lanterns"))
    );
    let liked = AnilistNews::Liked {
        user: "Jo".into(),
        page: Some("https://anilist.co/forum/thread/1/comment/2".into()),
    };
    assert_eq!(notices[2].what, liked);
    let kept = database.tracker_account_get(ANILIST).await.unwrap();
    assert_eq!(kept.unwrap().unread, 0);
}

fn did(id: u32, status: &str, progress: Option<&str>) -> Value {
    json!({
        "id": id, "status": status, "progress": progress, "createdAt": 500, "siteUrl": null,
        "replyCount": 1, "likeCount": 4, "isLiked": false,
        "user": { "name": "Ada", "siteUrl": "https://anilist.co/user/Ada", "avatar": null },
        "media": { "id": 5, "isAdult": false, "title": { "romaji": "Tou no Hi" } },
    })
}

#[tokio::test]
async fn an_activity_says_what_somebody_did() {
    let world = World::new().await;
    let mut adult = did(9, "completed", None);
    adult["media"]["isAdult"] = json!(true);
    let all = json!([
        did(1, "watched episode", Some("1 - 4")),
        did(2, "rewatched episode", Some("3")),
        did(3, "completed", None),
        did(4, "rewatched", None),
        did(5, "plans to watch", None),
        did(6, "paused watching", None),
        did(7, "dropped", None),
        did(8, "gazed at episode", Some("2")),
        adult,
        // Of a kind that was not asked for.
        {},
    ]);
    let page = json!({ "pageInfo": { "hasNextPage": true }, "activities": all });
    world.answers("activities", json!({ "Page": page })).await;

    let page = world.account.activity(2).await.unwrap();
    assert!(page.has_next_page);
    let episodes = |of: &str| of.to_owned();
    let expected = [
        ActivityKind::Watched {
            episodes: episodes("1 - 4"),
        },
        ActivityKind::Rewatched {
            episodes: episodes("3"),
        },
        ActivityKind::Completed,
        ActivityKind::CompletedAgain,
        ActivityKind::Planned,
        ActivityKind::Paused,
        ActivityKind::Dropped,
        ActivityKind::Other {
            words: "gazed at episode 2".into(),
        },
    ];
    let done: Vec<_> = page.activities.iter().map(|one| one.did.clone()).collect();
    assert_eq!(done, expected);
    let first = &page.activities[0];
    assert_eq!(first.by.name, "Ada");
    assert_eq!(first.show.anilist_id, AnilistId(5));
    let likes = ActivityLikes {
        count: 4,
        own: false,
    };
    assert_eq!(first.likes, likes);
    assert_eq!(world.sent().await[0]["variables"], json!({ "page": 2 }));
}

#[tokio::test]
async fn a_like_is_sent_only_where_it_changes_something() {
    let world = World::new().await;
    let likes = |own, count| json!({ "isLiked": own, "likeCount": count });
    world
        .answers("Activity(id", json!({ "Activity": likes(false, 4) }))
        .await;
    world
        .answers("ToggleLikeV2", json!({ "ToggleLikeV2": likes(true, 5) }))
        .await;

    let liked = world.account.like(7, true).await.unwrap();
    assert_eq!((liked.own, liked.count), (true, 5));
    assert_eq!(world.sent().await.len(), 2);
    // It is none there already.
    let liked = world.account.like(7, false).await.unwrap();
    assert_eq!((liked.own, liked.count), (false, 4));
    assert_eq!(world.sent().await.len(), 3);
}

#[tokio::test]
async fn those_the_user_follows_come_page_by_page() {
    let world = World::new().await;
    let people = json!([{ "name": "Ada", "siteUrl": null, "avatar": { "medium": "a.png" } }]);
    let page = json!({ "pageInfo": { "hasNextPage": false }, "following": people });
    world.answers("following(", json!({ "Page": page })).await;

    let page = world.account.following(1).await.unwrap();
    assert!(!page.has_next_page);
    assert_eq!(page.people[0].avatar_url.as_deref(), Some("a.png"));
    let asked = &world.sent().await[0]["variables"];
    assert_eq!(asked, &json!({ "page": 1, "userId": 42 }));
}
