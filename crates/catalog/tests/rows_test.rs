// SPDX-License-Identifier: GPL-3.0-or-later

//! The named rows of Home: what each holds, when AniList is asked for it, and in how many
//! requests.

#![allow(clippy::unwrap_used)]

mod common;

use moonreel_catalog::anilist::Priority;
use moonreel_catalog::{CatalogRow, RowId};
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::{LibraryPatch, LibraryStatus, Position, ShowData};
use serde_json::{Value, json};
use wiremock::ResponseTemplate;

use common::{World, media, stored_show};

const DAY: i64 = 24 * 3600;

fn row(name: &str) -> RowId {
    RowId::try_from(name.to_owned()).unwrap()
}

fn shows(row: &CatalogRow) -> Vec<u32> {
    row.shows
        .iter()
        .map(|card| card.show.anilist_id.0)
        .collect()
}

async fn put(world: &World, id: u32, status: LibraryStatus) {
    let database = &world.database;
    let stored = stored_show(AnilistId(id), &format!("Show {id}"));
    database.put_show(&stored, unix_now()).await.unwrap();
    let listed = database.set_library_status(AnilistId(id), status, unix_now());
    listed.await.unwrap();
}

async fn only(world: &World, name: &str) -> CatalogRow {
    world.catalog.rows(&[row(name)]).await.unwrap().remove(0)
}

async fn refresh(world: &World, names: &[&str]) {
    let ids: Vec<_> = names.iter().map(|name| row(name)).collect();
    let refreshed = world.catalog.refresh_rows(&ids, Priority::Visible).await;
    refreshed.unwrap();
}

fn list(ids: impl IntoIterator<Item = u32>) -> Value {
    json!({ "media": ids.into_iter().map(media).collect::<Vec<_>>() })
}

#[tokio::test]
async fn the_rows_of_anilist_are_asked_for_together_and_not_again_while_fresh() {
    let world = World::new().await;
    let anime = |id: u32| {
        let mut show = media(id);
        show["type"] = json!("ANIME");
        json!({ "mediaRecommendation": show })
    };
    let mut book = media(33);
    book["type"] = json!("MANGA");
    world
        .answers(json!({
            "trending": list(1..=12),
            "popular": list([1]),
            "season": list([2]),
            "upcoming": list([3]),
            "genre4": list([4]),
            "genre5": list([5]),
            "because0": { "media": [{ "recommendations": { "nodes": [
                anime(30), anime(31), { "mediaRecommendation": book },
                { "mediaRecommendation": null }, anime(32)
            ] } }] }
        }))
        .await;
    // One that is being watched is no news, and one that is planned may be.
    put(&world, 31, LibraryStatus::Watching).await;
    put(&world, 32, LibraryStatus::Planning).await;
    world.on_disk(AnilistId(2), "1", 5).await;
    let names = [
        "trending",
        "top10",
        "popular",
        "season",
        "upcoming",
        "genre:Drama",
        "genre:Slice of Life",
        "because:9",
    ];
    let ids: Vec<_> = names.iter().map(|name| row(name)).collect();
    let before = world.catalog.rows(&ids).await.unwrap();
    assert!(before.iter().all(|row| row.stale && row.shows.is_empty()));

    refresh(&world, &names).await;
    refresh(&world, &names).await;

    let sent = world.queries().await;
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0]["variables"]["genre5"], json!("Slice of Life"));
    assert_eq!(sent[1]["variables"], json!({ "because0": 9 }));
    let rows = world.catalog.rows(&ids).await.unwrap();
    assert!(
        rows.iter()
            .all(|row| !row.stale && row.fetched_at.is_some())
    );
    let found: Vec<_> = rows.iter().map(shows).collect();
    assert_eq!(found[0], (1..=12).collect::<Vec<_>>());
    assert_eq!(found[1], (1..=10).collect::<Vec<_>>());
    assert_eq!(
        found[2..],
        [vec![1], vec![2], vec![3], vec![4], vec![5], vec![30, 32]]
    );
    // Each card says what this computer has of the show.
    let of_season = &rows[3].shows[0];
    assert_eq!(of_season.availability.unwrap().episode_count, 1);
    assert!(of_season.next.as_ref().unwrap().file_id.is_some());
    assert_eq!(rows[2].shows[0].availability, None);
    assert_eq!(rows[7].shows[1].status, Some(LibraryStatus::Planning));
}

#[tokio::test]
async fn trending_is_old_after_an_hour_and_the_rest_after_six() {
    let world = World::new().await;
    let kept = json!({ "about": "", "shows": [{ "id": 1, "airing": null }] });
    for (age, stale) in [
        (3_500, [false; 2]),
        (3_700, [true, false]),
        (21_700, [true; 2]),
    ] {
        for key in ["row:trending", "row:popular"] {
            let at = unix_now() - age;
            world.database.put_answer(key, &kept, at).await.unwrap();
        }
        let ids = ["trending", "popular"].map(row);
        let rows = world.catalog.rows(&ids).await.unwrap();
        assert_eq!([rows[0].stale, rows[1].stale], stale, "{age}");
    }
}

#[tokio::test]
async fn a_row_that_cannot_be_asked_for_again_stays_as_it_was() {
    let world = World::new().await;
    world.answers(json!({ "trending": list([1]) })).await;
    refresh(&world, &["trending"]).await;
    let kept = json!({ "about": "", "shows": [{ "id": 1, "airing": null }] });
    let old = unix_now() - 7_200;
    let key = "row:trending";
    world.database.put_answer(key, &kept, old).await.unwrap();
    world.server.reset().await;
    world.answers_with(ResponseTemplate::new(500)).await;

    let asked = [row("trending")];
    let refreshed = world.catalog.refresh_rows(&asked, Priority::Background);

    assert!(refreshed.await.is_err());
    let trending = only(&world, "trending").await;
    assert_eq!(shows(&trending), [1]);
    assert!(trending.stale && trending.fetched_at == Some(old));
}

#[tokio::test]
async fn rows_about_the_users_lists_ask_nothing_while_those_are_empty() {
    let world = World::new().await;

    refresh(&world, &["airing_today", "franchise_next", "continue"]).await;

    assert!(world.queries().await.is_empty());
    for name in ["airing_today", "franchise_next"] {
        let row = only(&world, name).await;
        assert!(!row.stale && row.shows.is_empty(), "{name}");
    }
}

#[tokio::test]
async fn what_airs_today_is_of_the_users_shows_and_asked_again_when_those_change() {
    let world = World::new().await;
    put(&world, 1, LibraryStatus::Watching).await;
    put(&world, 2, LibraryStatus::Dropped).await;
    put(&world, 3, LibraryStatus::Planning).await;
    let now = unix_now();
    let airing = |id: u32, at: i64| json!({ "episode": 5, "airingAt": at, "media": media(id) });
    // The second is from a day before, as the kept row of yesterday has it.
    world
        .answers(json!({
            "airing": { "airingSchedules": [airing(1, now), airing(3, now - 2 * DAY)] }
        }))
        .await;

    refresh(&world, &["airing_today"]).await;
    refresh(&world, &["airing_today"]).await;

    let sent = world.queries().await;
    assert_eq!(sent.len(), 1);
    let mut asked: Vec<u32> =
        serde_json::from_value(sent[0]["variables"]["airing"].clone()).unwrap();
    asked.sort_unstable();
    assert_eq!(asked, [1, 3]);
    let today = only(&world, "airing_today").await;
    assert_eq!(shows(&today), [1]);
    assert_eq!(today.shows[0].airing.unwrap().episode, 5);

    put(&world, 4, LibraryStatus::Watching).await;
    assert!(only(&world, "airing_today").await.stale);
}

#[tokio::test]
async fn the_franchise_goes_on_with_sequels_that_are_out_and_not_begun() {
    let world = World::new().await;
    for id in [1, 2] {
        put(&world, id, LibraryStatus::Completed).await;
    }
    put(&world, 12, LibraryStatus::Watching).await;
    let related = |id: u32, relation: &str, kind: &str, status: &str| {
        let mut show = media(id);
        show["type"] = json!(kind);
        show["status"] = json!(status);
        json!({ "relationType": relation, "node": show })
    };
    world
        .answers(json!({ "sequels": { "media": [
            { "id": 1, "relations": { "edges": [
                related(11, "SEQUEL", "ANIME", "FINISHED"),
                related(12, "SEQUEL", "ANIME", "RELEASING"),
                related(13, "PREQUEL", "ANIME", "FINISHED"),
                related(14, "SEQUEL", "MANGA", "FINISHED"),
                related(15, "SEQUEL", "ANIME", "NOT_YET_RELEASED")
            ] } },
            { "id": 2, "relations": { "edges": [
                related(11, "SEQUEL", "ANIME", "FINISHED"),
                related(16, "SEQUEL", "ANIME", "RELEASING")
            ] } }
        ] } }))
        .await;

    refresh(&world, &["franchise_next"]).await;

    let next = only(&world, "franchise_next").await;
    let mut found = shows(&next);
    found.sort_unstable();
    assert_eq!(found, [11, 16]);
}

#[tokio::test]
async fn the_rows_about_this_computer_need_no_anilist() {
    let world = World::new().await;
    let database = &world.database;
    let now = unix_now();
    let [begun, next, missing, ready, planned, done, recent] = [1, 2, 3, 4, 5, 6, 7].map(AnilistId);
    for (id, status) in [
        (begun, LibraryStatus::Watching),
        (next, LibraryStatus::Watching),
        (missing, LibraryStatus::Watching),
        (ready, LibraryStatus::Planning),
        (planned, LibraryStatus::Planning),
        (done, LibraryStatus::Completed),
        (recent, LibraryStatus::Completed),
    ] {
        put(&world, id.0, status).await;
        let known = ShowData {
            status: Some("FINISHED".into()),
            episodes_total: Some(12),
            ..stored_show(id, "Show")
        };
        database.put_show(&known, now).await.unwrap();
    }
    let position = Position {
        seconds: 60.0,
        duration: Some(1_400.0),
        mode: Mode::Sub,
    };
    let first = EpisodeNumber("1".into());
    for (id, at) in [(begun, now), (recent, now), (done, now - 100 * DAY)] {
        let kept = database.put_position(id, &first, position, at);
        kept.await.unwrap();
    }
    world.on_disk(next, "1", 10).await;
    world.on_disk(missing, "2", 20).await;
    world.on_disk(ready, "1", 30).await;

    let names = [
        "continue",
        "up_next",
        "new_on_disk",
        "ready_to_start",
        "rewatch",
    ];
    let rows = world.catalog.rows(&names.map(row)).await.unwrap();

    assert!(
        rows.iter()
            .all(|row| !row.stale && row.fetched_at.is_none())
    );
    let found: Vec<_> = rows.iter().map(shows).collect();
    assert!(found[0].contains(&begun.0));
    assert_eq!(
        found[1..],
        [vec![next.0], vec![4, 3, 2], vec![ready.0], vec![done.0]]
    );
    let card = rows[0]
        .shows
        .iter()
        .find(|card| card.show.anilist_id == begun);
    let episode = card.unwrap().next.clone().unwrap();
    assert_eq!((episode.position, episode.file_id), (60.0, None));
    assert!(world.queries().await.is_empty());
}

#[tokio::test]
async fn the_users_taste_names_what_rows_can_be_of() {
    let world = World::new().await;
    let known = ShowData {
        genres: vec!["Drama".into()],
        ..stored_show(AnilistId(1), "Lighthouse")
    };
    let database = &world.database;
    database.put_show(&known, unix_now()).await.unwrap();
    let empty = world.catalog.taste().await.unwrap();
    assert!(empty.because.is_empty() && empty.genres.is_empty());
    let rules = moonreel_storage::LibraryRules {
        auto_add: false,
        auto_complete: false,
    };
    let first = [EpisodeNumber("1".into())];
    let marked = database.set_watched(AnilistId(1), &first, true, rules, unix_now());
    marked.await.unwrap();

    let mine = LibraryPatch {
        status: Some(LibraryStatus::Paused),
        collections: Some(vec!["At sea: calm".into()]),
        ..LibraryPatch::default()
    };
    let listed = database.change_library_entry(AnilistId(1), &mine, unix_now());
    listed.await.unwrap();
    database.add_collection("Empty", unix_now()).await.unwrap();

    let taste = world.catalog.taste().await.unwrap();

    assert_eq!(taste.because[0].title, "Lighthouse");
    assert_eq!(taste.genres, ["Drama"]);
    assert_eq!(taste.collections, ["At sea: calm"]);
    let row = RowId::try_from("collection:At sea: calm".to_owned()).unwrap();
    let rows = world.catalog.rows(&[row]).await.unwrap();
    assert_eq!(rows[0].shows[0].show.anilist_id, AnilistId(1));
    assert_eq!(rows[0].fetched_at, None);
}

#[tokio::test]
async fn what_is_recommended_beside_the_best_finished_shows_is_new_to_the_user() {
    let world = World::new().await;
    for (id, score) in [(1, 90), (2, 70)] {
        put(&world, id, LibraryStatus::Completed).await;
        let scored = LibraryPatch {
            score: Some(Some(score)),
            ..LibraryPatch::default()
        };
        let database = &world.database;
        let changed = database.change_library_entry(AnilistId(id), &scored, unix_now());
        changed.await.unwrap();
    }
    put(&world, 12, LibraryStatus::Planning).await;
    let beside = |of: &[(u32, i64)]| {
        let nodes = of.iter().map(|(id, rating)| {
            let mut show = media(*id);
            show["type"] = json!("ANIME");
            json!({ "rating": rating, "mediaRecommendation": show })
        });
        json!({ "recommendations": { "nodes": nodes.collect::<Vec<_>>() } })
    };
    world
        .answers(json!({ "recommended": { "media": [
            beside(&[(11, 500), (12, 400), (13, 10)]),
            beside(&[(13, 20), (14, 30)])
        ] } }))
        .await;

    refresh(&world, &["recommended"]).await;

    let row = only(&world, "recommended").await;
    // The one beside both comes first, however few people said so.
    assert_eq!(shows(&row), [13, 11, 14]);
    assert!(!row.stale);
}
