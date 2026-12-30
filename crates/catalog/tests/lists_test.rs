// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

mod common;

use std::net::TcpListener;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::{HistoryEvent, LibraryFile, LibraryRules, LibraryStatus, Position};
use serde_json::json;
use tokio::sync::mpsc::unbounded_channel;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

use common::{World, fallback_result, media, stored_show};
use moonreel_catalog::{Catalog, RowId};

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
async fn a_sitting_has_its_file_and_where_the_episode_stands_now() {
    let world = World::new().await;
    world.on_disk(AnilistId(7), "1", 10).await;
    let one = EpisodeNumber("1".into());
    let position = Position {
        seconds: 300.0,
        duration: Some(1440.0),
        mode: Mode::Sub,
    };
    let kept = world
        .database
        .put_position(AnilistId(7), &one, position, 100);
    kept.await.unwrap();
    sat(&world, 7, "1", 100).await;
    sat(&world, 7, "2", 200).await;

    let items = world.catalog.history(None, 5).await.unwrap().items;

    assert_eq!((items[0].file_id, items[0].position), (None, 0.0));
    assert!(items[1].file_id.is_some());
    assert_eq!(
        (items[1].position, items[1].duration, items[1].watched),
        (300.0, Some(1440.0), false)
    );
}

#[tokio::test]
async fn a_show_on_disk_says_where_its_files_are_and_how_much_was_watched() {
    let world = World::new().await;
    let database = &world.database;
    world.on_disk(AnilistId(7), "1", 10).await;
    world.on_disk(AnilistId(7), "2", 20).await;
    world.on_disk(AnilistId(8), "1", 30).await;
    let listed = database.set_library_status(AnilistId(8), LibraryStatus::Watching, 50);
    listed.await.unwrap();
    let first = [EpisodeNumber("1".into())];
    let rules = LibraryRules {
        auto_add: true,
        auto_complete: true,
    };
    let marked = database.set_watched(AnilistId(8), &first, true, rules, 60);
    marked.await.unwrap();

    let shows = world.catalog.local_shows().await.unwrap();

    let ids: Vec<u32> = shows
        .iter()
        .map(|show| show.card.show.anilist_id.0)
        .collect();
    assert_eq!(ids, [8, 7]);
    assert_eq!((shows[0].watched, shows[1].watched), (1, 0));
    let folder = shows[1].makeup.folders.as_slice();
    assert_eq!((folder.len(), folder[0].bytes), (1, 2));
    let roots = database.library_roots().await.unwrap();
    assert_eq!((roots[0].files, roots[0].bytes), (3, 3));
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
    for id in [1, 2, 3] {
        imported(&world, id).await;
    }
    // AniList flags the second and does not know the third.
    world
        .answers(json!({ "Page": { "media": [media(1), flagged(2)] } }))
        .await;

    assert!(world.catalog.fetch_missing().await);

    let known = world.database.show(AnilistId(1)).await.unwrap().unwrap();
    assert_eq!(known.data.title_romaji.as_deref(), Some("Tou no Hi"));
    assert_eq!(world.database.show(AnilistId(2)).await.unwrap(), None);
    // Neither of the two is described, and neither is asked about again for a day.
    let left = world.database.shows_to_fetch().await.unwrap();
    assert_eq!(left, [AnilistId(2), AnilistId(3)]);
    assert!(!world.catalog.fetch_missing().await);
    assert_eq!(world.queries().await.len(), 1);
}

#[tokio::test]
async fn shows_that_could_not_be_asked_for_are_asked_for_when_anilist_is_reached_again() {
    let world = World::new().await;
    imported(&world, 1).await;
    // A port where the first request is turned away, and where AniList then answers.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let catalog = common::catalog(
        &world.database,
        &world.settings,
        &world.folder,
        listener.local_addr().unwrap(),
    );
    let mut reach = catalog.reach();
    let (tell, mut told) = unbounded_channel();

    let back = async {
        let turned_away = tokio::task::spawn_blocking(move || {
            drop(listener.accept());
            listener
        });
        let listener = turned_away.await.unwrap();
        reach.wait_for(|reached| !reached).await.unwrap();
        let server = MockServer::builder().listener(listener).start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({ "data": { "GenreCollection": [], "Page": { "media": [media(1)] } } }),
            ))
            .mount(&server)
            .await;
        // As the Retry of the offline banner does.
        catalog.check_connection().await.unwrap();
        told.recv().await.unwrap();
    };
    tokio::select! {
        () = catalog.keep_described(move || tell.send(()).unwrap()) => {}
        () = back => {}
    }

    assert!(world.database.show(AnilistId(1)).await.unwrap().is_some());
}

#[tokio::test]
async fn shows_that_anilist_failed_over_are_asked_for_after_its_next_answer() {
    let world = World::new().await;
    // One show more than a request names, and AniList fails at the second request.
    for id in 1..=51 {
        imported(&world, id).await;
    }
    let first = ResponseTemplate::new(200)
        .set_body_json(json!({ "data": { "Page": { "media": [media(1)] } } }));
    for response in [first, ResponseTemplate::new(500)] {
        Mock::given(method("POST"))
            .respond_with(response)
            .up_to_n_times(1)
            .mount(&world.server)
            .await;
    }
    world
        .answers(json!({ "GenreCollection": [], "Page": { "media": [media(51)] } }))
        .await;
    let (tell, mut told) = unbounded_channel();

    let back = async {
        // The first page has come, and the pass has ended at the second.
        told.recv().await.unwrap();
        // Another request is answered.
        world.catalog.check_connection().await.unwrap();
        told.recv().await.unwrap();
    };
    tokio::select! {
        () = world.catalog.keep_described(move || { let _ = tell.send(()); }) => {}
        () = back => {}
    }

    assert!(world.database.show(AnilistId(51)).await.unwrap().is_some());
    // AniList was reached all along, so the banner had nothing to say.
    let reach = world.catalog.reach();
    assert!(*reach.borrow());
}

#[tokio::test]
async fn shows_added_while_others_are_asked_about_are_asked_about_next() {
    let world = World::new().await;
    imported(&world, 1).await;
    let mut held = world
        .answers_when_told(json!({ "Page": { "media": [media(1)] } }))
        .await;
    let (tell, mut told) = unbounded_channel();

    let adding = async {
        held.arrived().await;
        imported(&world, 2).await;
        world.catalog.shows_added();
        held.release();
        told.recv().await.unwrap();
        held.arrived().await;
        held.release();
    };
    tokio::select! {
        () = world.catalog.keep_described(move || { let _ = tell.send(()); }) => {}
        () = adding => {}
    }

    let queries = world.queries().await;
    assert_eq!(queries[1]["variables"]["ids"], json!([2]));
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

/// Three shows as an import leaves them: a title of the file, and for two of them what was
/// watched.
async fn imported_from_a_file(world: &World) {
    let now = unix_now();
    let entry = |id: u32, status: &str| json!({"anilist_id": id, "status": status, "title": format!("Show {id}")});
    let row = |id: u32| {
        json!({"anilist_id": id, "episode": "1", "position_s": 30, "duration_s": 1400,
               "updated_at": now})
    };
    let file = json!({
        "format": "moonreel-library",
        "version": 1,
        "exported_at": "2026-01-01T00:00:00Z",
        "entries": [entry(1, "watching"), entry(2, "watching"), entry(3, "planning")],
        "progress": [row(1), row(2)],
        "history": [{"anilist_id": 2, "episode": "1", "started_at": now}],
    });
    let file = LibraryFile::parse(file.to_string().as_bytes()).unwrap();
    world.database.import_library(&file, now).await.unwrap();
}

/// The shows that the Watching list, Continue watching, the planned ones and the history show.
async fn shown(catalog: &Catalog) -> (u32, Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>) {
    let list = catalog.library(LibraryStatus::Watching).await.unwrap();
    let continued = &catalog.rows(&[RowId::Continue]).await.unwrap()[0];
    let planned = catalog.library(LibraryStatus::Planning).await.unwrap();
    let history = catalog.history(None, 10).await.unwrap();
    (
        list.counts.watching,
        list.entries
            .iter()
            .map(|item| item.show.anilist_id.0)
            .collect(),
        continued
            .shows
            .iter()
            .map(|card| card.show.anilist_id.0)
            .collect(),
        planned
            .entries
            .iter()
            .map(|item| item.show.anilist_id.0)
            .collect(),
        history
            .items
            .iter()
            .map(|item| item.show.anilist_id.0)
            .collect(),
    )
}

fn flagged(id: u32) -> serde_json::Value {
    let mut show = media(id);
    show["isAdult"] = json!(true);
    show
}

#[tokio::test]
async fn a_flagged_show_is_in_no_list_and_what_the_user_has_of_it_stays() {
    let world = World::new().await;
    imported_from_a_file(&world).await;
    world
        .answers(json!({ "Page": { "media": [media(1), flagged(2), flagged(3)] } }))
        .await;

    assert!(world.catalog.fetch_missing().await);

    let nothing_of_them = (1, vec![1], vec![1], vec![], vec![]);
    assert_eq!(shown(&world.catalog).await, nothing_of_them);
    // Kept, with the name the file gave.
    let export = world.database.export_library(unix_now()).await.unwrap();
    let kept: Vec<_> = export
        .entries
        .iter()
        .map(|entry| (entry.anilist_id, entry.title.clone().unwrap_or_default()))
        .collect();
    assert!(kept.contains(&(2, "Show 2".into())), "{kept:?}");
    assert!(kept.contains(&(3, "Show 3".into())), "{kept:?}");
    assert_eq!((export.progress.len(), export.history.len()), (2, 1));

    // A later run that cannot ask still knows.
    let later = world.restarted();
    assert_eq!(shown(&later).await, nothing_of_them);

    // And it comes back once AniList no longer flags it.
    world.server.reset().await;
    world
        .answers(json!({ "Page": { "media": [media(2), media(3)] } }))
        .await;
    assert!(later.fetch_missing().await);
    let all_of_them = (2, vec![1, 2], vec![1, 2], vec![3], vec![2]);
    let mut found = shown(&later).await;
    found.1.sort_unstable();
    found.2.sort_unstable();
    assert_eq!(found, all_of_them);
}

#[tokio::test]
async fn a_show_flagged_before_the_library_names_it_is_in_no_list_once_it_does() {
    let world = World::new().await;
    world.answers(json!({ "Media": flagged(1) })).await;
    world.catalog.refresh_show(AnilistId(1)).await.unwrap();

    // As the player does, a few seconds after the page has asked.
    let position = Position {
        seconds: 30.0,
        duration: Some(1400.0),
        mode: Mode::Sub,
    };
    let database = &world.database;
    database
        .put_position(
            AnilistId(1),
            &EpisodeNumber("1".into()),
            position,
            unix_now(),
        )
        .await
        .unwrap();
    sat(&world, 1, "1", unix_now()).await;

    assert_eq!(
        shown(&world.catalog).await,
        (0, vec![], vec![], vec![], vec![])
    );
}

#[tokio::test]
async fn a_fetch_that_only_takes_a_show_from_the_lists_is_a_change() {
    let world = World::new().await;
    imported(&world, 2).await;
    world
        .answers(json!({ "Page": { "media": [flagged(2)] } }))
        .await;

    assert!(world.catalog.fetch_missing().await);
    // Nothing changes by hearing it again.
    assert!(!world.catalog.fetch_missing().await);
}
