// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

mod common;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_storage::{HistoryEvent, LibraryStatus, Position};
use serde_json::json;
use wiremock::ResponseTemplate;

use common::{World, fallback_result, media, stored_show};

async fn sat(world: &World, id: u32, number: &str, started_at: i64) {
    let event = HistoryEvent {
        anilist_id: AnilistId(id),
        episode: EpisodeNumber(number.into()),
        started_at,
        ended_at: started_at + 60,
        seconds_watched: 60.0,
        backend: "mpv".into(),
        was_local: false,
        mode: None,
    };
    world.database.add_history_event(&event).await.unwrap();
}

#[tokio::test]
async fn a_page_names_each_show_and_says_whether_another_follows() {
    let world = World::new().await;
    let database = &world.database;
    let show = stored_show(AnilistId(7), "Paper Harbour");
    database.put_show(&show, 1).await.unwrap();
    for at in [100, 200, 300] {
        sat(&world, 7, "1", at).await;
    }
    // Nothing is known of this one.
    sat(&world, 8, "2", 400).await;

    let first = world.catalog.history(None, 2).await.unwrap();
    let titles: Vec<(&str, i64)> = first
        .items
        .iter()
        .map(|item| (item.show.title.as_str(), item.started_at))
        .collect();
    assert_eq!(titles, [("", 400), ("Paper Harbour", 300)]);

    let second = world.catalog.history(first.next, 2).await.unwrap();
    let times: Vec<i64> = second.items.iter().map(|item| item.started_at).collect();
    assert_eq!(times, [200, 100]);
    // The last page is full, and nothing follows it.
    assert_eq!(second.next, None);
}

#[tokio::test]
async fn a_list_names_each_show_and_the_episode_to_go_on_with() {
    let world = World::new().await;
    let database = &world.database;
    let mut show = stored_show(AnilistId(7), "Paper Harbour");
    // All of it has aired, so there is an episode 1, though no source was seen to have it.
    show.status = Some("FINISHED".into());
    show.episodes_total = Some(12);
    database.put_show(&show, 1).await.unwrap();
    let added = database.set_library_status(AnilistId(7), LibraryStatus::Planning, 50);
    added.await.unwrap();

    let list = world
        .catalog
        .library(LibraryStatus::Planning)
        .await
        .unwrap();

    assert_eq!(list.counts.planning, 1);
    let item = &list.entries[0];
    assert_eq!(
        (item.show.title.as_str(), item.added_at),
        ("Paper Harbour", 50)
    );
    assert!(item.show.info.is_some());
    // No list of the source says that it has an episode.
    assert_eq!((&item.next, item.started, item.new), (&None, false, false));

    let source = fallback_result("paper", 0, "Paper Harbour");
    let stored = database.replace_source(AnilistId(7), &source, None, 10);
    assert!(stored.await.unwrap());
    let number = EpisodeNumber("1".into());
    let episodes = std::slice::from_ref(&number);
    let stored = database.put_source_episodes(AnilistId(7), &source.source_ref, None, episodes, 10);
    assert!(stored.await.unwrap());
    let position = Position {
        seconds: 30.0,
        duration: Some(100.0),
        mode: Mode::Dub,
    };
    let saved = database.put_position(AnilistId(7), &number, position, 20);
    saved.await.unwrap();

    let list = world
        .catalog
        .library(LibraryStatus::Planning)
        .await
        .unwrap();

    let item = &list.entries[0];
    assert_eq!(
        (&item.next, item.started, item.mode),
        (&Some(number), true, Some(Mode::Dub))
    );
}

/// A show on a list of which nothing is known but its ID, as an import leaves it.
async fn imported(world: &World, id: u32) {
    world
        .database
        .set_library_status(AnilistId(id), LibraryStatus::Planning, 1)
        .await
        .unwrap();
}

#[tokio::test]
async fn the_shows_of_the_library_that_are_not_described_are_asked_for_once() {
    let world = World::new().await;
    for id in [1, 2] {
        imported(&world, id).await;
    }
    let mut adult = media(2);
    adult["isAdult"] = json!(true);
    world
        .answers(json!({ "Page": { "media": [media(1), adult] } }))
        .await;

    assert!(world.catalog.fetch_missing().await);

    let known = world.database.show(AnilistId(1)).await.unwrap().unwrap();
    assert_eq!(known.data.title_romaji.as_deref(), Some("Tou no Hi"));
    assert_eq!(world.database.show(AnilistId(2)).await.unwrap(), None);
    // Only the adult one, of which nothing may be kept, is left to ask for.
    let left = world.database.shows_to_fetch().await.unwrap();
    assert_eq!(left, [AnilistId(2)]);
}

#[tokio::test]
async fn shows_that_cannot_be_asked_for_stay_as_they_are() {
    let world = World::new().await;
    imported(&world, 1).await;
    world.answers_with(ResponseTemplate::new(500)).await;

    assert!(!world.catalog.fetch_missing().await);

    let left = world.database.shows_to_fetch().await.unwrap();
    assert_eq!(left, [AnilistId(1)]);
}
