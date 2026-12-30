// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use moonreel_catalog::{CatalogError, Moves};
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_storage::{Database, LocalMediaFile, MatchStatus, Position, StoredSource};
use serde_json::json;

use common::{World, titled};

const WRONG: AnilistId = AnilistId(5);
const RIGHT: AnilistId = AnilistId(9);

/// Writes down what it is told, and saves a last position as a running session would.
struct Told {
    database: Database,
    /// Whether the session is still under the old ID.
    behind: AtomicBool,
    lines: Mutex<Vec<String>>,
}

impl Told {
    fn new(world: &World) -> Self {
        Self {
            database: world.database.clone(),
            behind: AtomicBool::new(true),
            lines: Mutex::default(),
        }
    }

    fn lines(&self) -> Vec<String> {
        std::mem::take(&mut *self.lines.lock().unwrap())
    }

    fn write(&self, line: String) {
        self.lines.lock().unwrap().push(line);
    }
}

impl Moves for Told {
    async fn moving(&self, from: AnilistId, to: AnilistId, title: Option<String>) {
        if self.behind.swap(false, Ordering::Relaxed) {
            save(&self.database, from, "2", 77.0).await;
        }
        let title = title.unwrap_or_default();
        self.write(format!("{} goes on as {} {title}", from.0, to.0));
    }

    fn moved(&self, shows: &[AnilistId]) {
        let shows: Vec<_> = shows.iter().map(|id| id.0).collect();
        self.write(format!("changed {shows:?}"));
    }
}

fn episode(number: &str) -> EpisodeNumber {
    EpisodeNumber(number.into())
}

async fn save(database: &Database, id: AnilistId, number: &str, seconds: f64) {
    let position = Position {
        seconds,
        duration: Some(1400.0),
        mode: Mode::Sub,
    };
    database
        .put_position(id, &episode(number), position, 20)
        .await
        .unwrap();
}

async fn position(world: &World, id: AnilistId, number: &str) -> Option<f64> {
    let row = world.database.episode_progress(id, &episode(number)).await;
    row.unwrap().map(|row| row.seconds)
}

async fn source(world: &World, id: AnilistId) -> Option<StoredSource> {
    world.database.source_of(id, "made-up").await.unwrap()
}

/// The address of the wrong show, whose AniList ID was guessed at the time 10.
const GUESSED: &str = "INSERT INTO source_refs
    (anilist_id, provider, kind, query, result_index, source_title, confidence, updated_at)
  VALUES (5, 'made-up', 'fallback', 'tou', 1, 'Tou no Hi', 0.95, 10);";

/// AniList has the right show, with this many episodes.
async fn anilist_has(world: &World, episodes: u32) {
    let mut show = titled(RIGHT.0, "Tou no Hi");
    show["episodes"] = json!(episodes);
    world.answers(json!({ "Media": show })).await;
}

// Wrong show?

async fn rematch(world: &World, from: AnilistId, to: AnilistId, told: &Told) {
    world.catalog.rematch(from, to, told).await.unwrap();
}

#[tokio::test]
async fn another_entry_for_a_guess_takes_everything_along() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    world.run(GUESSED).await;
    save(&world.database, WRONG, "1", 40.0).await;
    let told = Told::new(&world);

    rematch(&world, WRONG, RIGHT, &told).await;
    let row = source(&world, RIGHT).await.unwrap();
    assert!(row.manual && !row.verified);
    assert_eq!(source(&world, WRONG).await, None);
    assert_eq!(position(&world, RIGHT, "1").await, Some(40.0));
    let lines = told.lines();
    assert_eq!(lines.last().unwrap(), "changed [5, 9]");

    // Another change of mind takes it along again.
    let third = AnilistId(11);
    rematch(&world, RIGHT, third, &told).await;
    assert_eq!(position(&world, third, "1").await, Some(40.0));
}

/// A folder that a scan took for the wrong show, with an episode that counts on from it.
const FOLDER: &str = "INSERT INTO library_roots (id, path, label) VALUES (1, '/anime', 'Anime');
  INSERT INTO local_groups (id, root_id, rel_path, parsed_title, inferred_kind, anilist_id,
                            match_status, updated_at)
    VALUES (1, 1, 'Tou', 'Tou', 'series', 5, 'needs_review', 1);
  INSERT INTO local_files (group_id, anilist_id, path, size_bytes, mtime_unix, episode,
                           file_episode, episode_sort, added_at)
    VALUES (1, 5, '/anime/Tou/1.mkv', 1, 1, '1', '1', 1, 1),
           (1, 6, '/anime/Tou/13.mkv', 1, 1, '1', '13', 1, 1);";

async fn folder(world: &World) -> (Option<AnilistId>, MatchStatus, bool) {
    let group = world.database.local_group(1).await.unwrap().unwrap();
    (group.anilist_id, group.match_status, group.manual)
}

/// Which show each file is of, and as which episode.
async fn files(world: &World) -> Vec<(u32, String)> {
    let files = world.database.local_files_for_root(1).await.unwrap();
    let place = |file: LocalMediaFile| (file.anilist_id.unwrap().0, file.episode.unwrap().0);
    files.into_iter().map(place).collect()
}

#[tokio::test]
async fn a_folder_goes_to_the_chosen_show_for_good_and_what_was_watched_stays() {
    let world = World::new().await;
    anilist_has(&world, 24).await;
    world.run(FOLDER).await;
    save(&world.database, WRONG, "1", 40.0).await;
    let told = Told::new(&world);

    rematch(&world, WRONG, RIGHT, &told).await;

    assert_eq!(
        folder(&world).await,
        (Some(RIGHT), MatchStatus::Matched, true)
    );
    assert_eq!(files(&world).await, [(9, "1".into()), (9, "13".into())]);
    assert_eq!(position(&world, WRONG, "1").await, Some(40.0));
    assert_eq!(position(&world, RIGHT, "1").await, None);
    assert_eq!(told.lines().last().unwrap(), "changed [5, 9]");
}

#[tokio::test]
async fn a_folder_goes_along_with_an_address_whose_records_stay() {
    let world = World::new().await;
    anilist_has(&world, 24).await;
    world.run(GUESSED).await;
    world.run("UPDATE source_refs SET verified = 1").await;
    world.run(FOLDER).await;

    rematch(&world, WRONG, RIGHT, &Told::new(&world)).await;

    assert_eq!(
        folder(&world).await,
        (Some(RIGHT), MatchStatus::Matched, true)
    );
}

#[tokio::test]
async fn the_same_entry_settles_the_guess_for_a_folder() {
    let world = World::new().await;
    world.run(FOLDER).await;

    rematch(&world, WRONG, WRONG, &Told::new(&world)).await;

    assert_eq!(
        folder(&world).await,
        (Some(WRONG), MatchStatus::Matched, true)
    );
    // The one that counts on is where it was placed.
    assert_eq!(files(&world).await, [(5, "1".into()), (6, "1".into())]);
}

/// As on a page that is still open at the ID its address was taken from.
#[tokio::test]
async fn a_choice_for_a_show_without_an_address_is_an_error() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    world.run(GUESSED).await;
    let told = Told::new(&world);
    rematch(&world, WRONG, RIGHT, &told).await;
    told.lines();

    let answer = world.catalog.rematch(WRONG, AnilistId(11), &told).await;
    assert!(matches!(answer, Err(CatalogError::ResultGone)));
    assert!(source(&world, RIGHT).await.unwrap().manual);
    assert!(told.lines().is_empty());
}

#[tokio::test]
async fn progress_of_a_confirmed_show_stays_when_its_address_goes() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    world.run(GUESSED).await;
    world
        .run("UPDATE source_refs SET verified = 1, confidence = NULL")
        .await;
    let database = &world.database;
    save(database, WRONG, "1", 40.0).await;
    let told = Told::new(&world);

    rematch(&world, WRONG, RIGHT, &told).await;
    assert_eq!(position(&world, WRONG, "1").await, Some(40.0));
    assert_eq!(position(&world, RIGHT, "1").await, None);
    let row = source(&world, RIGHT).await.unwrap();
    // The source said it of the other ID.
    assert!(row.manual && !row.verified);
    assert_eq!(source(&world, WRONG).await, None);
}

#[tokio::test]
async fn the_same_entry_settles_a_tentative_match() {
    let world = World::new().await;
    world.run(GUESSED).await;
    let told = Told::new(&world);
    rematch(&world, WRONG, WRONG, &told).await;
    let row = source(&world, WRONG).await.unwrap();
    assert!(row.manual && !row.needs_check && row.confidence.is_none());
    assert_eq!(told.lines(), ["changed [5]"]);
}

/// Its ID was known, so what was recorded since the lookup is meant for this very show.
#[tokio::test]
async fn the_same_entry_for_an_address_that_was_looked_up_is_a_choice_from_now_on() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    world.run(GUESSED).await;
    world.run("UPDATE source_refs SET confidence = NULL").await;
    let database = &world.database;
    save(database, WRONG, "1", 40.0).await;
    let told = Told::new(&world);
    told.behind.store(false, Ordering::Relaxed);

    rematch(&world, WRONG, WRONG, &told).await;
    rematch(&world, WRONG, RIGHT, &told).await;

    assert_eq!(position(&world, WRONG, "1").await, Some(40.0));
    assert_eq!(position(&world, RIGHT, "1").await, None);
}
