// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

mod common;

use moonreel_catalog::ShowCard;
use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::{LibraryStatus, ShowData};
use serde_json::{Value, json};

use common::{World, stored_show, titled};

/// A show AniList has described, under these names.
async fn known(world: &World, id: u32, english: &str, synonyms: &[&str]) -> AnilistId {
    let show = ShowData {
        title_english: Some(english.into()),
        synonyms: synonyms.iter().map(|name| (*name).into()).collect(),
        ..stored_show(AnilistId(id), &format!("Romaji {id}"))
    };
    let shows = [show];
    let kept = world.database.put_listed_shows(&shows, unix_now());
    kept.await.unwrap();
    AnilistId(id)
}

async fn listed(world: &World, id: AnilistId) {
    let database = &world.database;
    let listed = database.set_library_status(id, LibraryStatus::Planning, unix_now());
    listed.await.unwrap();
}

fn ids(cards: &[ShowCard]) -> Vec<u32> {
    cards.iter().map(|card| card.show.anilist_id.0).collect()
}

fn found(shows: &[Value]) -> Value {
    json!({
        "shows": { "media": shows },
        "studios": { "studios": [{ "id": 11, "name": "Lantern Works" }] },
        "people": { "staff": [
            { "id": 7, "name": { "full": "Lan Terner" }, "image": { "medium": "https://s4.anilist.co/7.png" } },
            { "id": 8, "name": { "full": null }, "image": null },
        ] },
    })
}

#[tokio::test]
async fn ones_own_shows_are_found_by_any_of_their_names_and_nobody_is_asked() {
    let world = World::new().await;
    let whole = known(&world, 1, "Beyond the Lantern: Keeper", &[]).await;
    let start = known(&world, 2, "Lantern Keeper", &[]).await;
    let apart = known(&world, 3, "The Keepers of a Lantern", &[]).await;
    let synonym = known(&world, 4, "Harbour", &["LANTERN-KEEPER II"]).await;
    let other = known(&world, 5, "Lantern", &[]).await;
    for id in [whole, start, apart, other] {
        world.on_disk(id, "1", 10).await;
    }
    // On a list as well, it is among those on this computer only.
    listed(&world, start).await;
    listed(&world, synonym).await;
    // Known, and neither here nor on a list.
    known(&world, 6, "Lantern Keeper", &[]).await;

    let own = world.catalog.search_own(" lantern  keeper").await.unwrap();
    assert_eq!(ids(&own.on_disk), [2, 1, 3]);
    assert_eq!(ids(&own.on_list), [4]);
    assert_eq!(own.on_list[0].status, Some(LibraryStatus::Planning));

    let none = world.catalog.search_own(" - ").await.unwrap();
    assert!(none.on_disk.is_empty() && none.on_list.is_empty());
    assert_eq!(world.queries().await.len(), 0);
}

#[tokio::test]
async fn shows_studios_and_people_come_in_one_request() {
    let world = World::new().await;
    world
        .answers(found(&[titled(9, "B"), titled(4, "A")]))
        .await;
    let results = world.catalog.search(" lan ").await.unwrap().unwrap();
    assert_eq!(ids(&results.shows), [9, 4]);
    assert_eq!(results.studios[0].name, "Lantern Works");
    // Someone without a name cannot be shown.
    let people: Vec<_> = results.people.iter().map(|person| person.id).collect();
    assert_eq!(people, [7]);

    let empty = world.catalog.search("  ").await.unwrap().unwrap();
    assert!(empty.shows.is_empty());
    let queries = world.queries().await;
    assert_eq!(queries.len(), 1);
    assert_eq!(queries[0]["variables"]["text"], "lan");
}

#[tokio::test]
async fn a_later_search_takes_the_place_of_one_that_waits() {
    let world = World::new().await;
    let mut held = world.answers_when_told(found(&[titled(9, "B")])).await;
    let first = world.catalog.search("lan");
    let second = async {
        // The first is on its way.
        held.arrived().await;
        world.catalog.search(" ").await
    };
    let (first, second) = tokio::join!(first, second);
    assert!(first.unwrap().is_none());
    assert!(second.unwrap().is_some());
    held.release();
}
