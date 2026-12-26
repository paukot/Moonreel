// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Mutex;

use moonreel_catalog::{CatalogError, Moves, Rematch, Source};
use moonreel_common::error::CommandError;
use moonreel_common::ids::{
    AnilistId, EpisodeNumber, LocalId, Mode, SourceRef, SourceRefKind, SourceShow, WantedShow,
};
use moonreel_storage::{Database, Guess, LibraryStatus, Position, StoredSource};
use serde_json::json;
use wiremock::ResponseTemplate;

use common::{World, fallback_result, titled};

const WRONG: AnilistId = AnilistId(5);
const RIGHT: AnilistId = AnilistId(9);

/// Writes down what it is told, and saves a last position as a running session would.
struct Told {
    database: Database,
    lines: Mutex<Vec<String>>,
}

impl Told {
    fn new(world: &World) -> Self {
        Self {
            database: world.database.clone(),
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
        if let WantedShow::Anilist(from) = from {
            save(&self.database, from, "2", 77.0).await;
        }
        let title = title.unwrap_or_default();
        self.write(format!("{from:?} goes on as {} {title}", to.0));
    }

    fn moved(&self, shows: &[AnilistId]) {
        let shows: Vec<_> = shows.iter().map(|id| id.0).collect();
        self.write(format!("changed {shows:?}"));
    }

    fn corrected(&self, title: String) {
        self.write(format!("matched to {title}"));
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
    let database = &world.database;
    assert!(
        database
            .remember_guess(WRONG, &result(), guess, 10)
            .await
            .unwrap()
    );
}

/// AniList has the right show, with this many episodes.
async fn anilist_has(world: &World, episodes: u32) {
    let mut show = titled(RIGHT.0, "Tou no Hi");
    show["episodes"] = json!(episodes);
    world.answers(json!({ "Media": show })).await;
}

#[tokio::test]
async fn a_wrong_guess_takes_everything_along() {
    let world = World::new().await;
    anilist_has(&world, 1).await;
    guess(&world).await;
    save(&world.database, WRONG, "1", 40.0).await;
    let rules = moonreel_storage::LibraryRules::from(&*world.settings.current());
    world
        .database
        .mark_watched(WRONG, &episode("1"), Mode::Sub, rules, 30)
        .await
        .unwrap();
    let told = Told::new(&world);

    world
        .catalog
        .correct(WRONG, RIGHT, &confirmed(), &told)
        .await
        .unwrap();

    // What the session saved last, before it was told, is there too.
    assert_eq!(position(&world, RIGHT, "2").await, Some(77.0));
    assert!(position(&world, RIGHT, "1").await.is_some());
    assert!(
        world
            .database
            .show_progress(WRONG)
            .await
            .unwrap()
            .is_empty()
    );
    let entry = world.database.library_entry(RIGHT).await.unwrap().unwrap();
    // Judged by the data that was asked for before the move.
    assert_eq!(entry.status, LibraryStatus::Completed);
    assert_eq!(world.database.library_entry(WRONG).await.unwrap(), None);
    let row = source(&world, RIGHT).await.unwrap();
    assert!(row.verified && !row.manual && row.confidence.is_none());
    assert_eq!(row.fallback(), Some(result().source_ref));
    assert_eq!(source(&world, WRONG).await, None);
    assert_eq!(
        told.lines(),
        [
            "Anilist(AnilistId(5)) goes on as 9 Tou no Hi",
            "changed [5, 9]",
            "matched to Tou no Hi",
        ]
    );
}

#[tokio::test]
async fn two_corrections_at_once_are_one() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    guess(&world).await;
    let told = Told::new(&world);
    let show = confirmed();
    let correct = || world.catalog.correct(WRONG, RIGHT, &show, &told);

    let (first, second) = tokio::join!(correct(), correct());
    first.unwrap();
    second.unwrap();
    let told = told.lines();
    let toasts = told.iter().filter(|line| line.starts_with("matched"));
    assert_eq!(toasts.count(), 1, "{told:?}");
    assert!(source(&world, RIGHT).await.unwrap().verified);
}

#[tokio::test]
async fn a_correction_that_was_cut_off_is_finished_by_the_next() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    guess(&world).await;
    save(&world.database, WRONG, "1", 40.0).await;
    let told = Told::new(&world);
    // As far as the first one came: everything is moved, the address not confirmed.
    let rules = moonreel_storage::LibraryRules::from(&*world.settings.current());
    world
        .database
        .rekey_show(WRONG, RIGHT, rules, 30)
        .await
        .unwrap();
    assert!(source(&world, RIGHT).await.unwrap().is_guess());

    world
        .catalog
        .correct(WRONG, RIGHT, &confirmed(), &told)
        .await
        .unwrap();
    assert!(source(&world, RIGHT).await.unwrap().verified);
    assert_eq!(position(&world, RIGHT, "1").await, Some(40.0));
    assert!(told.lines().is_empty());
}

#[tokio::test]
async fn what_was_there_before_the_guess_stays_with_its_show() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    let database = &world.database;
    database
        .set_library_status(WRONG, LibraryStatus::Planning, 5)
        .await
        .unwrap();
    guess(&world).await;
    let told = Told::new(&world);

    world
        .catalog
        .correct(WRONG, RIGHT, &confirmed(), &told)
        .await
        .unwrap();
    assert!(database.library_entry(WRONG).await.unwrap().is_some());
    assert_eq!(database.library_entry(RIGHT).await.unwrap(), None);
    assert_eq!(source(&world, WRONG).await, None);
    assert!(source(&world, RIGHT).await.unwrap().verified);
}

#[tokio::test]
async fn without_anilist_the_source_names_the_right_show() {
    let world = World::new().await;
    world.answers_with(ResponseTemplate::new(503)).await;
    guess(&world).await;
    let told = Told::new(&world);
    world
        .catalog
        .correct(WRONG, RIGHT, &confirmed(), &told)
        .await
        .unwrap();
    assert_eq!(told.lines().last().unwrap(), "matched to Tou no Hi");
    let title = world.database.show_title(RIGHT).await.unwrap();
    assert_eq!(title.as_deref(), Some("Tou no Hi"));
}

#[tokio::test]
async fn an_address_the_user_chose_is_not_corrected() {
    let world = World::new().await;
    let database = &world.database;
    let chosen = StoredSource::chosen(WRONG, &result(), 10);
    database.choose_source(WRONG, &chosen).await.unwrap();
    save(database, WRONG, "1", 40.0).await;
    let told = Told::new(&world);

    world
        .catalog
        .correct(WRONG, RIGHT, &confirmed(), &told)
        .await
        .unwrap();
    assert!(source(&world, WRONG).await.unwrap().manual);
    assert_eq!(position(&world, WRONG, "1").await, Some(40.0));
    assert!(told.lines().is_empty());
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
    assert_eq!(told.lines().last().unwrap(), "changed [5, 9]");

    // Another change of mind takes it along again.
    let third = AnilistId(11);
    rematch(&world, open, Rematch::Anilist(third), &told).await;
    assert_eq!(position(&world, third, "1").await, Some(40.0));
}

#[tokio::test]
async fn progress_of_a_confirmed_show_stays_when_its_address_goes() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    guess(&world).await;
    let database = &world.database;
    database
        .confirm_source(WRONG, "made-up", None, 15)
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
    assert_eq!(told.lines(), ["changed [5]"]);

    // For a show that nothing is stored about, the other result is the show.
    let local = WantedShow::Local(LocalId(3));
    let to = Rematch::Source(confirmed());
    assert_eq!(
        rematch(&world, local, to, &told).await,
        WantedShow::Anilist(RIGHT)
    );
}

// Shows without an ID

struct FakeEngine {
    names: Option<AnilistId>,
    asked: Mutex<Vec<String>>,
}

impl Source for FakeEngine {
    async fn episodes(&self, show: LocalId, _: Mode) -> Result<Vec<EpisodeNumber>, CommandError> {
        self.asked.lock().unwrap().push(format!("list {}", show.0));
        Ok(vec![episode("3"), episode("4")])
    }

    async fn resolve(
        &self,
        show: LocalId,
        episode: &EpisodeNumber,
        _: Mode,
    ) -> Result<Option<AnilistId>, CommandError> {
        let line = format!("resolve {} {}", show.0, episode.0);
        self.asked.lock().unwrap().push(line);
        Ok(self.names)
    }
}

#[tokio::test]
async fn a_show_is_identified_by_its_first_episode_once() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    let engine = FakeEngine {
        names: Some(RIGHT),
        asked: Mutex::default(),
    };
    let identify = || world.catalog.identify(LocalId(3), &engine);
    let (one, two) = tokio::join!(identify(), identify());
    assert_eq!((one.unwrap(), two.unwrap()), (RIGHT, RIGHT));
    assert_eq!(*engine.asked.lock().unwrap(), ["list 3", "resolve 3 3"]);
    assert!(world.database.show(RIGHT).await.unwrap().is_some());
}

#[tokio::test]
async fn a_show_the_source_does_not_name_is_told() {
    let world = World::new().await;
    let engine = FakeEngine {
        names: None,
        asked: Mutex::default(),
    };
    let error = world.catalog.identify(LocalId(3), &engine).await;
    let error = CommandError::from(error.unwrap_err());
    assert_eq!(error.code, "catalog.not_identified");
}

// Looking for a show at the source

#[tokio::test]
async fn a_show_is_searched_by_its_titles_in_order() {
    let world = World::new().await;
    let mut show = titled(RIGHT.0, "Tou no Hi");
    show["title"]["english"] = json!("Lighthouse");
    show["synonyms"] = json!(["TOU NO HI", "The Tower", ""]);
    world.answers(json!({ "Media": show })).await;
    let titles = world.catalog.titles_of(RIGHT).await;
    assert_eq!(titles, ["Lighthouse", "Tou no Hi", "The Tower"]);

    let find = async |results: &[&str]| {
        let results: Vec<_> = results.iter().map(|title| (*title).to_owned()).collect();
        world.catalog.find_among(RIGHT, &results).await
    };
    assert_eq!(find(&["Lighthouse Keepers", "tou no hi"]).await, Some(1));
    assert_eq!(find(&["Lighthouse Season 2"]).await, None);
    // Two that could be it, and one of them is spelled like it.
    assert_eq!(find(&["Light House", "Lighthouse"]).await, Some(1));
    assert_eq!(find(&["Lighthouse", "Lighthouse"]).await, None);
    assert_eq!(find(&[]).await, None);
}
