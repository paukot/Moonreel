// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use moonreel_catalog::{CatalogError, Moves, Rematch, ResultGuess, Source};
use moonreel_common::error::CommandError;
use moonreel_common::ids::{
    AnilistId, EpisodeNumber, LocalId, Mode, SourceRef, SourceRefKind, SourceShow, WantedShow,
};
use moonreel_storage::{Database, Guess, GuessOutcome, LibraryStatus, Position, StoredSource};
use serde_json::json;
use wiremock::ResponseTemplate;

use common::{World, fallback_result, stored_show, titled};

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

    fn readdressed(&self, show: AnilistId, by_user: bool) {
        let by = if by_user { "the user" } else { "a resolve" };
        self.write(format!("{} has lost its address by {by}", show.0));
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
            // For a play that began while everything was moved.
            "Anilist(AnilistId(5)) goes on as 9 Tou no Hi",
            "changed [5, 9]",
            "5 has lost its address by a resolve",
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
    // The second one switches no session: what plays as 5 by then is show 5.
    let switched = told.iter().filter(|line| line.contains("goes on as"));
    assert_eq!(switched.count(), 2, "{told:?}");
    assert!(source(&world, RIGHT).await.unwrap().verified);
}

/// Two results can be guessed to be the same show.
#[tokio::test]
async fn a_correction_leaves_a_result_that_was_opened_while_it_waited() {
    let world = World::new().await;
    let show = titled(RIGHT.0, "Tou no Hi");
    let mut held = world.answers_when_told(json!({ "Media": show })).await;
    guess(&world).await;
    let told = Told::new(&world);
    let named = confirmed();
    let correcting = world.catalog.correct(WRONG, RIGHT, &named, &told);
    let other = SourceShow {
        local_id: Some(LocalId(3)),
        ..fallback_result("tou", 2, "Tou no Hi Zoku")
    };
    let opening = async {
        held.arrived().await;
        let guess = ResultGuess {
            anilist_id: WRONG,
            confidence: 0.9,
            tentative: true,
        };
        let open = world.catalog.open_result(&other, guess, &told).await;
        held.release();
        open
    };

    let (corrected, open) = tokio::join!(correcting, opening);
    corrected.unwrap();
    assert_eq!(open.unwrap(), WantedShow::Anilist(WRONG));
    let row = source(&world, WRONG).await.unwrap();
    assert!(row.is_guess() && row.leads_to(&other.source_ref));
    // No session is switched: the one that plays now has the other address.
    assert_eq!(told.lines(), ["changed [5]"]);
    // What the source said is kept.
    let row = source(&world, RIGHT).await.unwrap();
    assert!(row.verified && row.leads_to(&result().source_ref));
}

#[tokio::test]
async fn a_correction_leaves_what_the_user_settled_while_it_waited() {
    let world = World::new().await;
    let show = titled(RIGHT.0, "Tou no Hi");
    let mut held = world.answers_when_told(json!({ "Media": show })).await;
    guess(&world).await;
    let told = Told::new(&world);
    let named = confirmed();
    let correcting = world.catalog.correct(WRONG, RIGHT, &named, &told);
    let third = AnilistId(11);
    let known = stored_show(third, "Third");
    let database = &world.database;
    database
        .put_show(&known, moonreel_common::time::unix_now())
        .await
        .unwrap();
    let choosing = async {
        held.arrived().await;
        let to = Rematch::Anilist(third);
        let open = world
            .catalog
            .rematch(WantedShow::Anilist(WRONG), to, &told)
            .await;
        held.release();
        open
    };

    let (corrected, open) = tokio::join!(correcting, choosing);
    corrected.unwrap();
    assert_eq!(open.unwrap(), WantedShow::Anilist(third));
    assert!(source(&world, third).await.unwrap().manual);
    assert_eq!(source(&world, RIGHT).await, None);
    let lines = told.lines();
    assert!(lines.iter().all(|line| !line.contains("as 9")), "{lines:?}");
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
    let lines = told.lines();
    // The title of the wrong show must not stay with what plays.
    assert_eq!(lines[0], "Anilist(AnilistId(5)) goes on as 9 Tou no Hi");
    assert_eq!(lines.last().unwrap(), "matched to Tou no Hi");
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
    assert_eq!(source(&world, RIGHT).await, None);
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
    let lines = told.lines();
    let last = ["changed [5, 9]", "5 has lost its address by the user"];
    assert!(lines.ends_with(&last.map(String::from)), "{lines:?}");

    // Another change of mind takes it along again.
    let third = AnilistId(11);
    rematch(&world, open, Rematch::Anilist(third), &told).await;
    assert_eq!(position(&world, third, "1").await, Some(40.0));
}

/// As on a page that is still open at the wrong ID after a correction.
#[tokio::test]
async fn a_choice_for_a_show_without_an_address_is_an_error() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    guess(&world).await;
    let told = Told::new(&world);
    world
        .catalog
        .correct(WRONG, RIGHT, &confirmed(), &told)
        .await
        .unwrap();
    told.lines();

    let to = Rematch::Anilist(AnilistId(11));
    let answer = world
        .catalog
        .rematch(WantedShow::Anilist(WRONG), to, &told)
        .await;
    assert!(matches!(answer, Err(CatalogError::ResultGone)));
    assert!(source(&world, RIGHT).await.unwrap().verified);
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
    let last = ["changed [9]", "9 has lost its address by the user"];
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
    assert_eq!(
        told.lines(),
        ["changed [5]", "5 has lost its address by the user"]
    );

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

// Shows without an ID

struct FakeEngine {
    names: Option<AnilistId>,
    /// The versions it has not got.
    lacks: Vec<Mode>,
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
        mode: Mode,
    ) -> Result<Option<AnilistId>, CommandError> {
        let line = format!("resolve {} {}", show.0, episode.0);
        self.asked.lock().unwrap().push(line);
        if self.lacks.contains(&mode) {
            return Err(CommandError::new("engine.no_sources"));
        }
        Ok(self.names)
    }
}

#[tokio::test]
async fn a_show_is_identified_by_its_first_episode_once() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    let engine = FakeEngine {
        names: Some(RIGHT),
        lacks: Vec::new(),
        asked: Mutex::default(),
    };
    let identify = || world.catalog.identify(LocalId(3), &engine);
    let (one, two) = tokio::join!(identify(), identify());
    assert_eq!((one.unwrap(), two.unwrap()), (RIGHT, RIGHT));
    assert_eq!(*engine.asked.lock().unwrap(), ["list 3", "resolve 3 3"]);
    assert!(world.database.show(RIGHT).await.unwrap().is_some());
}

#[tokio::test]
async fn a_show_that_lacks_the_usual_version_is_identified_by_the_other() {
    let world = World::new().await;
    anilist_has(&world, 12).await;
    let engine = FakeEngine {
        names: Some(RIGHT),
        lacks: vec![world.settings.current().mode],
        asked: Mutex::default(),
    };
    let id = world.catalog.identify(LocalId(3), &engine).await;
    assert_eq!(id.unwrap(), RIGHT);
    let asked = engine.asked.lock().unwrap();
    assert_eq!(*asked, ["list 3", "resolve 3 3", "resolve 3 3"]);
}

#[tokio::test]
async fn a_show_the_source_does_not_name_is_told() {
    let world = World::new().await;
    // Also when it has the show in neither version.
    for lacks in [Vec::new(), vec![Mode::Sub, Mode::Dub]] {
        let engine = FakeEngine {
            names: None,
            lacks,
            asked: Mutex::default(),
        };
        let error = world.catalog.identify(LocalId(3), &engine).await;
        let error = CommandError::from(error.unwrap_err());
        assert_eq!(error.code, "catalog.not_identified");
    }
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
