// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use moonreel_catalog::{CatalogError, Moves, Rematch};
use moonreel_common::ids::{
    AnilistId, EpisodeNumber, LocalId, Mode, SourceRef, SourceRefKind, SourceShow, WantedShow,
};
use moonreel_storage::{Database, Guess, GuessOutcome, Position, StoredSource};
use serde_json::json;

use common::{World, fallback_result, titled};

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
    async fn moving(&self, from: WantedShow, to: AnilistId, title: Option<String>) {
        if let WantedShow::Anilist(from) = from
            && self.behind.swap(false, Ordering::Relaxed)
        {
            save(&self.database, from, "2", 77.0).await;
        }
        let title = title.unwrap_or_default();
        self.write(format!("{from:?} goes on as {} {title}", to.0));
    }

    fn moved(&self, shows: &[AnilistId], replaced: Option<AnilistId>) {
        let shows: Vec<_> = shows.iter().map(|id| id.0).collect();
        let replaced = replaced.map(|id| format!(", and {} had another address", id.0));
        self.write(format!("changed {shows:?}{}", replaced.unwrap_or_default()));
    }

    fn readdressed(&self, show: AnilistId) {
        self.write(format!("{} has lost its address", show.0));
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

fn result() -> SourceShow {
    fallback_result("tou", 1, "Tou no Hi")
}

/// The same with the ID the source named.
fn confirmed() -> SourceShow {
    SourceShow {
        anilist_id: Some(RIGHT),
        ..result()
    }
}

async fn guess(world: &World) {
    let guess = Guess {
        confidence: 0.95,
        needs_check: false,
    };
    let kept = world
        .database
        .remember_guess(WRONG, &result(), guess, 10)
        .await;
    assert_eq!(kept.unwrap(), GuessOutcome::Kept);
}

/// AniList has the right show, with this many episodes.
async fn anilist_has(world: &World, episodes: u32) {
    let mut show = titled(RIGHT.0, "Tou no Hi");
    show["episodes"] = json!(episodes);
    world.answers(json!({ "Media": show })).await;
}

// Wrong show?

async fn rematch(world: &World, show: WantedShow, to: Rematch, told: &Told) -> WantedShow {
    world.catalog.rematch(show, to, told).await.unwrap()
}

#[tokio::test]
async fn another_entry_for_a_guess_takes_everything_along() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    guess(&world).await;
    save(&world.database, WRONG, "1", 40.0).await;
    let told = Told::new(&world);
    let wrong = WantedShow::Anilist(WRONG);

    let open = rematch(&world, wrong, Rematch::Anilist(RIGHT), &told).await;
    assert_eq!(open, WantedShow::Anilist(RIGHT));
    let row = source(&world, RIGHT).await.unwrap();
    assert!(row.manual && !row.verified && row.fallback().is_some());
    assert_eq!(source(&world, WRONG).await, None);
    assert_eq!(position(&world, RIGHT, "1").await, Some(40.0));
    let lines = told.lines();
    let last = ["changed [5, 9]", "5 has lost its address"];
    assert!(lines.ends_with(&last.map(String::from)), "{lines:?}");

    // Another change of mind takes it along again.
    let third = AnilistId(11);
    rematch(&world, open, Rematch::Anilist(third), &told).await;
    assert_eq!(position(&world, third, "1").await, Some(40.0));
}

/// As on a page that is still open at the ID its address was taken from.
#[tokio::test]
async fn a_choice_for_a_show_without_an_address_is_an_error() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    guess(&world).await;
    let told = Told::new(&world);
    let wrong = WantedShow::Anilist(WRONG);
    rematch(&world, wrong, Rematch::Anilist(RIGHT), &told).await;
    told.lines();

    let to = Rematch::Anilist(AnilistId(11));
    let answer = world
        .catalog
        .rematch(WantedShow::Anilist(WRONG), to, &told)
        .await;
    assert!(matches!(answer, Err(CatalogError::ResultGone)));
    assert!(source(&world, RIGHT).await.unwrap().manual);
    assert!(told.lines().is_empty());
}

#[tokio::test]
async fn progress_of_a_confirmed_show_stays_when_its_address_goes() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    guess(&world).await;
    let database = &world.database;
    database
        .confirm_source(WRONG, &result().source_ref, None, 15)
        .await
        .unwrap();
    save(database, WRONG, "1", 40.0).await;
    let told = Told::new(&world);
    let wrong = WantedShow::Anilist(WRONG);

    rematch(&world, wrong, Rematch::Anilist(RIGHT), &told).await;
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
    guess(&world).await;
    let told = Told::new(&world);
    let show = WantedShow::Anilist(WRONG);
    rematch(&world, show, Rematch::Anilist(WRONG), &told).await;
    let row = source(&world, WRONG).await.unwrap();
    assert!(row.manual && !row.needs_check && row.confidence.is_none());
    assert_eq!(told.lines(), ["changed [5]"]);
}

/// Its ID was known, so what was recorded since the lookup is meant for this very show.
#[tokio::test]
async fn the_same_entry_for_an_address_that_was_looked_up_is_a_choice_from_now_on() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    let database = &world.database;
    let found = database.replace_source(WRONG, &result(), None, 10).await;
    assert!(found.unwrap());
    save(database, WRONG, "1", 40.0).await;
    let told = Told::new(&world);
    told.behind.store(false, Ordering::Relaxed);
    let show = WantedShow::Anilist(WRONG);

    rematch(&world, show, Rematch::Anilist(WRONG), &told).await;
    rematch(&world, show, Rematch::Anilist(RIGHT), &told).await;

    assert_eq!(position(&world, WRONG, "1").await, Some(40.0));
    assert_eq!(position(&world, RIGHT, "1").await, None);
}

#[tokio::test]
async fn an_entry_for_a_show_without_an_id_makes_it_an_ordinary_one() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    let address = [result().source_ref];
    let ids = world.database.remember_unmatched(&address, 1).await;
    let local = WantedShow::Local(ids.unwrap()[0]);
    let told = Told::new(&world);

    let open = rematch(&world, local, Rematch::Anilist(RIGHT), &told).await;
    assert_eq!(open, WantedShow::Anilist(RIGHT));
    assert!(source(&world, RIGHT).await.unwrap().manual);
    assert_eq!(told.lines().last().unwrap(), "changed [9]");

    // Its local ID is gone.
    let again = world
        .catalog
        .rematch(local, Rematch::Anilist(RIGHT), &told)
        .await;
    assert!(matches!(again, Err(CatalogError::ResultGone)));
}

#[tokio::test]
async fn a_result_without_an_id_replaces_the_address_that_its_show_had() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    let old = SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge {
                token: "token".into(),
            },
        },
        anilist_id: Some(RIGHT),
        ..result()
    };
    world.database.remember_shows(&[old], 10).await.unwrap();
    let address = [result().source_ref];
    let ids = world.database.remember_unmatched(&address, 1).await;
    let local = WantedShow::Local(ids.unwrap()[0]);
    let told = Told::new(&world);

    rematch(&world, local, Rematch::Anilist(RIGHT), &told).await;

    let row = source(&world, RIGHT).await.unwrap();
    assert_eq!(row.fallback(), Some(result().source_ref));
    let lines = told.lines();
    let last = ["changed [9]", "9 has lost its address"];
    assert_eq!(lines[lines.len() - 2..], last);
}

#[tokio::test]
async fn an_entry_that_had_another_address_is_said_to_have_lost_it() {
    for had_another in [true, false] {
        let world = World::new().await;
        anilist_has(&world, 12).await;
        guess(&world).await;
        let source_ref = SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge {
                token: "token".into(),
            },
        };
        let old = SourceShow {
            source_ref,
            ..confirmed()
        };
        if had_another {
            world.database.remember_shows(&[old], 10).await.unwrap();
        }
        let told = Told::new(&world);
        let show = WantedShow::Anilist(WRONG);
        rematch(&world, show, Rematch::Anilist(RIGHT), &told).await;

        let expected = if had_another {
            "changed [5, 9], and 9 had another address"
        } else {
            "changed [5, 9]"
        };
        let lines = told.lines();
        assert!(lines.iter().any(|line| line == expected), "{lines:?}");
    }
}

#[tokio::test]
async fn another_result_for_a_show_replaces_its_address_and_nothing_else() {
    let world = World::new().await;
    let database = &world.database;
    let old = SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge {
                token: "token".into(),
            },
        },
        anilist_id: Some(WRONG),
        ..result()
    };
    database.remember_shows(&[old], 10).await.unwrap();
    save(database, WRONG, "1", 40.0).await;
    let told = Told::new(&world);
    let show = WantedShow::Anilist(WRONG);

    let to = Rematch::Source(result());
    assert_eq!(rematch(&world, show, to, &told).await, show);
    let row = source(&world, WRONG).await.unwrap();
    assert!(row.manual && row.bridge().is_none());
    assert_eq!(row.fallback(), Some(result().source_ref));
    assert_eq!(position(&world, WRONG, "1").await, Some(40.0));
    assert_eq!(told.lines(), ["changed [5]", "5 has lost its address"]);

    // The same result once more is no other address.
    let to = Rematch::Source(result());
    rematch(&world, show, to, &told).await;
    assert_eq!(told.lines(), ["changed [5]"]);

    // For a show that nothing is stored about, the other result is the show.
    let local = WantedShow::Local(LocalId(3));
    let to = Rematch::Source(confirmed());
    assert_eq!(
        rematch(&world, local, to, &told).await,
        WantedShow::Anilist(RIGHT)
    );
}
