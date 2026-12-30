// SPDX-License-Identifier: GPL-3.0-or-later

//! The answers that are kept whole: the filtered catalog and its filters, the schedule, studios,
//! people and characters.

#![allow(clippy::unwrap_used)]

mod common;

use moonreel_catalog::{CatalogError, DiscoverQuery, ShowCard, WorksSort};
use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::LibraryStatus;
use serde_json::{Value, json};
use wiremock::ResponseTemplate;

use common::{World, media, stored_show};

const HOUR: i64 = 3600;

fn anime(id: u32) -> Value {
    let mut show = media(id);
    show["type"] = json!("ANIME");
    show
}

fn ids(shows: &[ShowCard]) -> Vec<u32> {
    shows.iter().map(|card| card.show.anilist_id.0).collect()
}

fn page(shows: &[u32], more: bool) -> Value {
    json!({ "Page": {
        "pageInfo": { "currentPage": 1, "hasNextPage": more, "total": 40 },
        "media": shows.iter().copied().map(media).collect::<Vec<_>>()
    } })
}

#[tokio::test]
async fn the_same_filters_are_asked_for_once_an_hour() {
    let world = World::new().await;
    world.answers(page(&[2, 1], true)).await;
    let filter = DiscoverQuery {
        genres: vec!["Drama".into()],
        ..Default::default()
    };
    let other = DiscoverQuery {
        page: Some(2),
        ..filter.clone()
    };

    let first = world.catalog.discover(&filter).await.unwrap();
    let again = world.catalog.discover(&filter).await.unwrap();
    assert_eq!(world.queries().await.len(), 1);
    world.catalog.discover(&other).await.unwrap();

    assert_eq!(world.queries().await.len(), 2);
    for found in [first, again] {
        assert_eq!(ids(&found.shows), [2, 1]);
        assert_eq!((found.has_next_page, found.total), (true, 40));
    }
}

#[tokio::test]
async fn what_is_on_this_computer_filters_too() {
    let world = World::new().await;
    world.answers(page(&[1], false)).await;
    let on_disk = DiscoverQuery {
        on_disk: true,
        ..Default::default()
    };
    // Nothing is, so there is nothing to ask.
    let none = world.catalog.discover(&on_disk).await.unwrap();
    assert!(none.shows.is_empty() && !none.has_next_page);
    assert!(world.queries().await.is_empty());

    let database = &world.database;
    for id in [2, 1, 3].map(AnilistId) {
        let stored = stored_show(id, "Show");
        database.put_show(&stored, unix_now()).await.unwrap();
        world.on_disk(id, "1", 5).await;
    }
    let planned = LibraryStatus::Planning;
    for id in [3, 4].map(AnilistId) {
        let listed = database.set_library_status(id, planned, unix_now());
        listed.await.unwrap();
    }
    for (on_disk, in_list, name, expected) in [
        (true, None, "id_in", json!([1, 2, 3])),
        (true, Some(true), "id_in", json!([3])),
        (true, Some(false), "id_in", json!([1, 2])),
        (false, Some(true), "id_in", json!([3, 4])),
        (false, Some(false), "id_not_in", json!([3, 4])),
    ] {
        let filter = DiscoverQuery {
            on_disk,
            in_list,
            ..Default::default()
        };
        world.catalog.discover(&filter).await.unwrap();
        let sent = world.queries().await.pop().unwrap();
        assert_eq!(sent["variables"][name], expected, "{on_disk} {in_list:?}");
    }
}

#[tokio::test]
async fn the_filters_leave_out_what_is_for_adults() {
    let world = World::new().await;
    let tag = |name: &str, adult: bool| json!({ "name": name, "category": "Theme", "description": "About it.", "isAdult": adult });
    world
        .answers(json!({
            "GenreCollection": ["Drama", "Hentai"],
            "MediaTagCollection": [tag("Ships", false), tag("Other", true)]
        }))
        .await;

    world.catalog.filters().await.unwrap();
    let filters = world.catalog.filters().await.unwrap();

    assert_eq!(world.queries().await.len(), 1);
    assert_eq!(filters.genres, ["Drama"]);
    assert_eq!(filters.tags.len(), 1);
    assert_eq!(filters.tags[0].name, "Ships");
}

#[tokio::test]
async fn a_schedule_is_read_to_its_end_and_kept_for_an_hour() {
    let world = World::new().await;
    let from = unix_now();
    let to = from + 7 * 24 * HOUR;
    let mut adult = media(9);
    adult["isAdult"] = json!(true);
    // Every page says that another follows, which ends somewhere.
    world
        .answers(json!({ "Page": {
            "pageInfo": { "hasNextPage": true },
            "airingSchedules": [
                { "episode": 3, "airingAt": from, "media": media(1) },
                { "episode": 1, "airingAt": from + 5, "media": adult }
            ]
        } }))
        .await;

    world
        .catalog
        .schedule(from, from + 90 * 24 * HOUR)
        .await
        .unwrap();
    let sent = world.queries().await;
    // The start is part of what is asked for, and no more than a week.
    assert_eq!(sent[0]["variables"]["from"], json!(from - 1));
    assert_eq!(sent[0]["variables"]["to"], json!(to + HOUR));
    assert_eq!(sent.last().unwrap()["variables"]["page"], json!(sent.len()));

    world.server.reset().await;
    world
        .answers(json!({ "Page": {
            "pageInfo": { "hasNextPage": false },
            "airingSchedules": [
                { "episode": 3, "airingAt": from, "media": media(1) },
                { "episode": 4, "airingAt": from + 60, "media": media(1) },
                { "episode": 1, "airingAt": from + 90, "media": adult }
            ]
        } }))
        .await;
    world.catalog.schedule(from, to).await.unwrap();
    let schedule = world.catalog.schedule(from, to).await.unwrap();
    assert_eq!(world.queries().await.len(), 1);
    let airings = schedule
        .shows
        .iter()
        .map(|card| card.airing.unwrap().episode);
    assert_eq!(airings.collect::<Vec<_>>(), [3, 4]);
    assert!(!schedule.stale);

    // An old one is better than none, and says so.
    let key = format!("schedule:{from}:{to}");
    let airing = json!({ "episode": 3, "at": from });
    let kept = json!({ "about": null, "shows": [{ "id": 1, "airing": airing }] });
    let old = unix_now() - 2 * HOUR;
    world.database.put_answer(&key, &kept, old).await.unwrap();
    world.server.reset().await;
    world.answers_with(ResponseTemplate::new(500)).await;
    let schedule = world.catalog.schedule(from, to).await.unwrap();
    assert!(schedule.stale && schedule.fetched_at == old);
    assert_eq!(ids(&schedule.shows), [1]);
}

#[tokio::test]
async fn a_studio_comes_with_a_page_of_its_shows() {
    let world = World::new().await;
    world
        .answers(json!({ "Studio": {
            "id": 3, "name": "Studio", "isAnimationStudio": true,
            "media": { "pageInfo": { "hasNextPage": true }, "nodes": [anime(2), anime(1)] }
        } }))
        .await;

    world.catalog.studio(3, 2, WorksSort::Newest).await.unwrap();
    let page = world.catalog.studio(3, 2, WorksSort::Newest).await.unwrap();

    let sent = world.queries().await;
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0]["variables"],
        json!({ "id": 3, "page": 2, "sort": ["START_DATE_DESC"] })
    );
    assert_eq!(page.studio.name, "Studio");
    assert!(page.studio.animation && page.studio.has_next_page);
    assert_eq!(ids(&page.shows), [2, 1]);
}

#[tokio::test]
async fn someone_comes_with_what_they_voiced_and_what_else_they_did() {
    let world = World::new().await;
    let mut book = media(5);
    book["type"] = json!("MANGA");
    let character = |id: u32| json!({ "id": id, "name": { "full": "Keeper" }, "image": null });
    world
        .answers(json!({ "Staff": {
            "id": 12,
            "name": { "full": "Someone", "native": "誰か" },
            "image": { "large": "picture" },
            "description": "__Born:__ at [sea](https://example.org). ~!Leaves!~",
            "primaryOccupations": ["Voice Actor"],
            "characterMedia": { "pageInfo": { "hasNextPage": false }, "edges": [
                { "characterRole": "MAIN", "characters": [character(1), null, character(2)],
                  "node": anime(1) },
                { "characterRole": "MAIN", "characters": [character(3)], "node": book }
            ] },
            "staffMedia": { "pageInfo": { "hasNextPage": true }, "edges": [
                { "staffRole": "Director", "node": anime(1) },
                { "staffRole": "Script", "node": anime(4) }
            ] }
        } }))
        .await;

    let page = world
        .catalog
        .staff(12, 1, WorksSort::Popularity)
        .await
        .unwrap();

    let staff = page.staff;
    assert_eq!(staff.person.name, "Someone");
    assert_eq!(staff.person.description.as_deref(), Some("Born: at sea."));
    let voiced: Vec<_> = staff
        .voiced
        .iter()
        .map(|role| (role.anilist_id.0, role.character.id))
        .collect();
    assert_eq!(voiced, [(1, 1), (1, 2)]);
    let worked: Vec<_> = staff.worked.iter().map(|work| work.anilist_id.0).collect();
    assert_eq!(worked, [1, 4]);
    assert!(staff.has_next_page);
    assert_eq!(ids(&page.shows), [1, 4]);
}

#[tokio::test]
async fn a_character_comes_with_its_shows_and_the_voices_in_each() {
    let world = World::new().await;
    let voice = |id: u32, language: &str| json!({ "id": id, "name": { "full": "Voice" }, "languageV2": language, "image": null });
    world
        .answers(json!({ "Character": {
            "id": 11, "name": { "full": null, "native": "番人" }, "image": null,
            "description": null,
            "media": { "pageInfo": { "hasNextPage": false }, "edges": [{
                "characterRole": "MAIN",
                "voiceActors": [voice(12, "Japanese"), voice(13, "English")],
                "node": anime(1)
            }] }
        } }))
        .await;

    let page = world.catalog.character(11, 1, WorksSort::Popularity);
    let page = page.await.unwrap();

    // Without a name in Latin letters there is still one.
    assert_eq!(page.character.character.name, "番人");
    let role = &page.character.roles[0];
    assert_eq!(role.anilist_id, AnilistId(1));
    let languages: Vec<_> = role
        .voices
        .iter()
        .map(|voice| voice.language.as_deref())
        .collect();
    assert_eq!(languages, [Some("Japanese"), Some("English")]);
    assert_eq!(ids(&page.shows), [1]);
}

#[tokio::test]
async fn a_studio_or_someone_anilist_does_not_have_is_not_found() {
    let world = World::new().await;
    let gone = json!({ "errors": [{ "message": "Not Found.", "status": 404 }], "data": null });
    let response = ResponseTemplate::new(404).set_body_json(gone);
    world.answers_with(response).await;
    let sort = WorksSort::Popularity;

    let studio = world.catalog.studio(3, 1, sort).await;
    assert!(matches!(studio, Err(CatalogError::NotFound)));
    let staff = world.catalog.staff(3, 1, sort).await;
    assert!(matches!(staff, Err(CatalogError::NotFound)));
}

#[tokio::test]
async fn the_cast_has_its_voices_in_every_language() {
    let world = World::new().await;
    let voice = |id: u32, language: &str| json!({ "id": id, "name": { "full": "Voice" }, "languageV2": language, "image": null });
    world
        .answers(
            json!({ "Media": { "isAdult": false, "characters": { "edges": [{
            "role": "MAIN",
            "node": { "id": 11, "name": { "full": "Keeper" }, "image": { "medium": "k" } },
            "voiceActors": [voice(12, "Japanese"), voice(13, "French")]
        }] } } }),
        )
        .await;

    world.catalog.cast(AnilistId(7)).await.unwrap();
    let cast = world.catalog.cast(AnilistId(7)).await.unwrap();

    assert_eq!(world.queries().await.len(), 1);
    assert_eq!(cast[0].character.name, "Keeper");
    let voices: Vec<_> = cast[0].voices.iter().map(|voice| voice.person.id).collect();
    assert_eq!(voices, [12, 13]);
}

#[tokio::test]
async fn the_next_airing_of_a_show_being_watched_is_asked_for_again() {
    let world = World::new().await;
    let id = AnilistId(7);
    let mut airs = media(7);
    airs["status"] = json!("RELEASING");
    airs["nextAiringEpisode"] = json!({ "episode": 6, "airingAt": unix_now() + 100 * HOUR });
    world.answers(json!({ "Page": { "media": [airs] } })).await;
    let mut known = stored_show(id, "Show");
    known.status = Some("RELEASING".into());
    known.next_airing_episode = Some(5);
    known.next_airing_at = Some(unix_now() - 2 * HOUR);
    let database = &world.database;
    let seen = unix_now() - 3 * HOUR;
    database.put_show(&known, seen).await.unwrap();
    let watching = LibraryStatus::Watching;
    database
        .set_library_status(id, watching, seen)
        .await
        .unwrap();

    assert!(world.catalog.fetch_airings().await);
    // It is known now, so nothing is asked.
    assert!(!world.catalog.fetch_airings().await);

    assert_eq!(world.queries().await.len(), 1);
    let show = database.show(id).await.unwrap().unwrap();
    assert_eq!(show.data.next_airing_episode, Some(6));
}
