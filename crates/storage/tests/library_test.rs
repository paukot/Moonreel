// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{
    AnilistId, EpisodeNumber, MalId, Mode, SourceRef, SourceRefKind, SourceShow,
};
use moonreel_storage::{
    Airing, ContinueShow, Database, HistoryEvent, HistoryScope, LibraryCounts, LibraryEntry,
    LibraryPatch, LibraryRules, LibraryStatus, Position, SegmentKind, StorageError, StoredSegment,
    UpNext,
};
use sqlx::ConnectOptions;
use sqlx::sqlite::SqliteConnectOptions;
use tempfile::TempDir;

const SHOW: AnilistId = AnilistId(7);
const DAY: i64 = 24 * 60 * 60;
const ON: LibraryRules = LibraryRules {
    auto_add: true,
    auto_complete: true,
};
const OFF: LibraryRules = LibraryRules {
    auto_add: false,
    auto_complete: false,
};

struct Fixture {
    folder: TempDir,
    database: Database,
}

impl Fixture {
    async fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let file = folder.path().join("test.db");
        let database = Database::open(&file).await.unwrap();
        Self { folder, database }
    }

    async fn plain(&self) -> sqlx::SqliteConnection {
        SqliteConnectOptions::new()
            .filename(self.folder.path().join("test.db"))
            .connect()
            .await
            .unwrap()
    }

    async fn run(&self, sql: &'static str) {
        let mut plain = self.plain().await;
        sqlx::raw_sql(sql).execute(&mut plain).await.unwrap();
    }

    async fn count(&self, sql: &'static str) -> i64 {
        let mut plain = self.plain().await;
        sqlx::query_scalar(sql).fetch_one(&mut plain).await.unwrap()
    }

    /// As SQLite gives it, so that the test holds in every time zone.
    async fn day_of(&self, time: i64) -> Option<String> {
        let mut plain = self.plain().await;
        sqlx::query_scalar("SELECT date(?, 'unixepoch', 'localtime')")
            .bind(time)
            .fetch_one(&mut plain)
            .await
            .unwrap()
    }

    async fn watch(&self, number: &str, rules: LibraryRules, now: i64) -> bool {
        let db = &self.database;
        db.mark_watched(SHOW, &episode(number), Mode::Sub, rules, now)
            .await
            .unwrap()
            .changed
    }

    async fn play(&self, id: AnilistId, number: &str, seconds: f64, now: i64) {
        let position = Position {
            seconds,
            duration: Some(1400.0),
            mode: Mode::Sub,
        };
        let db = &self.database;
        db.put_position(id, &episode(number), position, now)
            .await
            .unwrap();
    }

    async fn list(&self, id: AnilistId, numbers: &[&str]) {
        self.list_of(id, None, numbers, 1).await;
    }

    async fn list_of(&self, id: AnilistId, mode: Option<Mode>, numbers: &[&str], at: i64) {
        let show = SourceShow {
            source_ref: SourceRef {
                provider: "made-up".into(),
                kind: SourceRefKind::Bridge {
                    token: id.0.to_string(),
                },
            },
            title: String::new(),
            anilist_id: None,
            local_id: None,
            mal_id: None,
        };
        let address = &show.source_ref;
        let db = &self.database;
        let known = db.replace_source(id, &show, Some(address), 1).await;
        assert!(known.unwrap());
        let numbers = episodes(numbers);
        let stored = db.put_source_episodes(id, address, mode, &numbers, at);
        assert!(stored.await.unwrap());
    }

    /// The next airing AniList has named for the show.
    async fn airs(&self, number: u32, at: i64) {
        let mut plain = self.plain().await;
        sqlx::query("UPDATE shows SET next_airing_episode = ?, next_airing_at = ?")
            .bind(number)
            .bind(at)
            .execute(&mut plain)
            .await
            .unwrap();
    }

    async fn entry(&self) -> Option<LibraryEntry> {
        self.database.library_entry(SHOW).await.unwrap()
    }

    async fn state(&self) -> (LibraryStatus, u32) {
        let entry = self.entry().await.unwrap();
        (entry.status, entry.progress)
    }

    async fn put(&self, status: LibraryStatus) {
        let db = &self.database;
        db.set_library_status(SHOW, status, 5).await.unwrap();
    }

    async fn rail(&self, now: i64) -> Vec<ContinueShow> {
        self.database.continue_watching(180, now).await.unwrap()
    }

    /// The rail as "show:episode", with "-" for a show that waits.
    async fn rail_text(&self, now: i64) -> Vec<String> {
        let text = |show: &ContinueShow| {
            let next = show.next.as_ref().map_or("-", |next| &next.episode.0);
            format!("{}:{next}", show.anilist_id.0)
        };
        self.rail(now).await.iter().map(text).collect()
    }
}

fn episode(number: &str) -> EpisodeNumber {
    EpisodeNumber(number.into())
}

fn episodes(numbers: &[&str]) -> Vec<EpisodeNumber> {
    numbers.iter().map(|number| episode(number)).collect()
}

#[tokio::test]
async fn the_first_watched_episode_adds_the_show_if_the_setting_allows_it() {
    let fixture = Fixture::new().await;
    assert!(fixture.watch("1", OFF, 100 * DAY).await);
    assert_eq!(fixture.entry().await, None);

    // The mark is old, the entry is new.
    assert!(fixture.watch("1", ON, 200 * DAY).await);
    let entry = fixture.entry().await.unwrap();
    assert_eq!((entry.status, entry.progress), (LibraryStatus::Watching, 1));
    assert_eq!(entry.started_on, fixture.day_of(200 * DAY).await);
    assert_eq!((entry.created_at, entry.updated_at), (200 * DAY, 200 * DAY));

    assert!(!fixture.watch("1", ON, 300 * DAY).await);
    assert_eq!(fixture.entry().await, Some(entry));
}

#[tokio::test]
async fn progress_counts_whole_episodes_without_a_gap() {
    let fixture = Fixture::new().await;
    for (number, progress) in [
        ("1", 1),
        ("2", 2),
        ("3", 3),
        ("3.5", 3),
        ("9", 3),
        ("5", 3),
        ("special", 3),
        // Closes the gap before 5, and 9 stays alone.
        ("4", 5),
    ] {
        fixture.watch(number, ON, 10).await;
        let state = fixture.state().await;
        assert_eq!(state, (LibraryStatus::Watching, progress), "{number}");
    }
}

#[tokio::test]
async fn watching_changes_the_status_as_the_rules_say() {
    use LibraryStatus::{Completed, Dropped, Paused, Planning, Watching};
    for (before, after) in [
        (Planning, Watching),
        (Paused, Watching),
        (Watching, Watching),
        (Completed, Completed),
        (Dropped, Dropped),
    ] {
        let fixture = Fixture::new().await;
        fixture.put(before).await;
        fixture.watch("1", ON, 100 * DAY).await;

        assert_eq!(fixture.state().await, (after, 1), "{before:?}");
        let started = fixture.entry().await.unwrap().started_on;
        let begins = matches!(before, Planning | Watching);
        assert_eq!(started.is_some(), begins, "{before:?}");
    }
}

#[tokio::test]
async fn the_last_episode_of_a_finished_show_completes_it() {
    use LibraryStatus::{Completed, Dropped, Watching};
    let off = LibraryRules {
        auto_complete: false,
        ..ON
    };
    for (show_status, start, rules, expected) in [
        ("FINISHED", Watching, ON, Completed),
        ("FINISHED", Watching, off, Watching),
        ("FINISHED", Dropped, ON, Dropped),
        ("RELEASING", Watching, ON, Watching),
    ] {
        let fixture = Fixture::new().await;
        fixture
            .run("INSERT INTO shows (anilist_id, episodes_total) VALUES (7, 2)")
            .await;
        sqlx::query("UPDATE shows SET status = ?")
            .bind(show_status)
            .execute(&mut fixture.plain().await)
            .await
            .unwrap();
        fixture.put(start).await;
        fixture.watch("1", rules, 100 * DAY).await;
        assert_eq!(fixture.state().await, (start, 1));
        fixture.watch("2", rules, 100 * DAY).await;

        let entry = fixture.entry().await.unwrap();
        assert_eq!((entry.status, entry.progress), (expected, 2));
        let day = fixture.day_of(100 * DAY).await;
        assert_eq!(entry.finished_on, day.filter(|_| expected == Completed));
    }
}

#[tokio::test]
async fn a_finished_show_that_is_watched_again_stays_where_the_user_put_it() {
    let fixture = Fixture::new().await;
    fixture
        .run("INSERT INTO shows (anilist_id, status, episodes_total) VALUES (7, 'FINISHED', 1)")
        .await;
    fixture.watch("1", ON, 10).await;
    assert_eq!(fixture.state().await.0, LibraryStatus::Completed);
    fixture.put(LibraryStatus::Watching).await;

    fixture.watch("1", ON, 20).await;

    assert_eq!(fixture.state().await.0, LibraryStatus::Watching);
}

#[tokio::test]
async fn a_show_put_on_a_list_counts_what_was_watched_before() {
    let fixture = Fixture::new().await;
    for number in ["1", "2", "4"] {
        fixture.watch(number, OFF, 10).await;
    }
    fixture.put(LibraryStatus::Paused).await;
    assert_eq!(fixture.state().await, (LibraryStatus::Paused, 2));
}

#[tokio::test]
async fn marks_set_and_taken_by_hand_move_the_count() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let first = episodes(&["1", "2", "3", "4"]);
    assert!(
        db.set_watched(SHOW, &first, true, ON, 10)
            .await
            .unwrap()
            .changed
    );
    assert!(
        !db.set_watched(SHOW, &first, true, ON, 11)
            .await
            .unwrap()
            .changed
    );
    assert_eq!(fixture.state().await.1, 4);

    // A gap below the count does not lower it.
    let gap = episodes(&["2"]);
    assert!(
        db.set_watched(SHOW, &gap, false, ON, 12)
            .await
            .unwrap()
            .changed
    );
    assert_eq!(fixture.state().await.1, 4);
    let last = episodes(&["3", "4"]);
    assert!(
        db.set_watched(SHOW, &last, false, ON, 13)
            .await
            .unwrap()
            .changed
    );
    // Only 1 is still watched.
    assert_eq!(fixture.state().await.1, 1);

    let row = db.episode_progress(SHOW, &episode("4")).await.unwrap();
    let row = row.unwrap();
    assert_eq!(
        (row.watched, row.watched_at, row.seconds),
        (false, None, 0.0)
    );
    assert!(
        !db.set_watched(SHOW, &[], true, ON, 14)
            .await
            .unwrap()
            .changed
    );
}

#[tokio::test]
async fn the_order_in_which_marks_are_taken_away_makes_no_difference() {
    for steps in [vec![vec!["5", "6"]], vec![vec!["5"], vec!["6"]]] {
        let fixture = Fixture::new().await;
        // The first three are counted without a mark, as from a tracker.
        fixture
            .run(
                "INSERT INTO library_entries (anilist_id, status, progress, created_at, updated_at)
                 VALUES (7, 'watching', 3, 1, 1)",
            )
            .await;
        let db = &fixture.database;
        let marked = episodes(&["4", "5", "6"]);
        db.set_watched(SHOW, &marked, true, ON, 10).await.unwrap();
        assert_eq!(fixture.state().await.1, 6);

        for step in &steps {
            let step = episodes(step);
            db.set_watched(SHOW, &step, false, ON, 11).await.unwrap();
        }
        assert_eq!(fixture.state().await.1, 4, "{steps:?}");

        let rest = episodes(&["4"]);
        db.set_watched(SHOW, &rest, false, ON, 12).await.unwrap();
        assert_eq!(fixture.state().await.1, 3);
    }
}

#[tokio::test]
async fn an_old_episode_played_again_does_not_finish_the_show_today() {
    let fixture = Fixture::new().await;
    fixture
        .run("INSERT INTO shows (anilist_id, status, episodes_total) VALUES (7, 'FINISHED', 2)")
        .await;
    fixture.watch("1", OFF, 10).await;
    fixture.watch("2", OFF, 10).await;

    fixture.watch("1", ON, 100 * DAY).await;
    // Nor does a new mark that does not count.
    fixture.watch("2.5", ON, 100 * DAY).await;

    assert_eq!(fixture.state().await, (LibraryStatus::Watching, 2));
    assert_eq!(fixture.entry().await.unwrap().finished_on, None);

    // The same without the first replay: the special makes the entry.
    let db = &fixture.database;
    db.remove_from_library(SHOW, false).await.unwrap();
    fixture.watch("special", ON, 100 * DAY).await;
    assert_eq!(fixture.state().await, (LibraryStatus::Watching, 2));
}

#[tokio::test]
async fn removing_a_show_keeps_what_was_watched_unless_told_otherwise() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    fixture.watch("1", ON, 10).await;
    db.remove_from_library(SHOW, false).await.unwrap();
    assert_eq!(fixture.entry().await, None);
    assert_eq!(db.show_progress(SHOW).await.unwrap().len(), 1);

    fixture.put(LibraryStatus::Planning).await;
    db.remove_from_library(SHOW, true).await.unwrap();
    assert_eq!(fixture.entry().await, None);
    assert!(db.show_progress(SHOW).await.unwrap().is_empty());
}

#[tokio::test]
async fn continue_watching_goes_on_where_the_user_stopped() {
    let fixture = Fixture::new().await;
    fixture.list(SHOW, &["1", "2", "2.5", "3", "4"]).await;

    fixture.play(SHOW, "1", 600.0, 10).await;
    let next = fixture.rail(20).await.remove(0).next.unwrap();
    assert_eq!(next.episode, episode("1"));
    assert_eq!((next.seconds, next.duration), (600.0, Some(1400.0)));

    // Episode 1 was left for 2, so it is not in progress any more.
    fixture.watch("2", ON, 11).await;
    assert_eq!(fixture.rail_text(20).await, ["7:2.5"]);
    fixture.watch("2.5", ON, 12).await;
    fixture.watch("3", ON, 12).await;
    assert_eq!(fixture.rail_text(20).await, ["7:4"]);

    // Going back to an earlier one counts.
    fixture.play(SHOW, "1", 700.0, 13).await;
    assert_eq!(fixture.rail_text(20).await, ["7:1"]);
}

#[tokio::test]
async fn a_show_that_waits_for_an_episode_comes_after_the_others() {
    let fixture = Fixture::new().await;
    fixture
        .run(
            "INSERT INTO shows
               (anilist_id, status, episodes_total, next_airing_episode, next_airing_at)
             VALUES (7, 'RELEASING', 12, 2, 5000), (9, 'FINISHED', 1, NULL, NULL);",
        )
        .await;
    fixture.list(SHOW, &["1"]).await;
    fixture.list(AnilistId(9), &["1"]).await;
    fixture.play(AnilistId(8), "3", 60.0, 10).await;
    fixture.watch("1", ON, 20).await;
    // The whole of a finished show: nothing will follow, so it is not listed.
    let db = &fixture.database;
    db.mark_watched(AnilistId(9), &episode("1"), Mode::Sub, OFF, 30)
        .await
        .unwrap();

    assert_eq!(fixture.rail_text(40).await, ["8:3", "7:-"]);
    let waiting = fixture.rail(40).await.remove(1);
    assert_eq!(
        waiting.awaited,
        Some(Airing {
            episode: 2,
            at: 5000
        })
    );
}

#[tokio::test]
async fn an_episode_is_new_when_it_aired_after_the_last_one_was_watched() {
    const WEEK: i64 = 7 * DAY;
    let fixture = Fixture::new().await;
    // Episode 4 airs in three weeks' time from 0, so episode 2 aired one week after 0.
    fixture
        .run(
            "INSERT INTO shows
               (anilist_id, status, episodes_total, next_airing_episode, next_airing_at)
             VALUES (7, 'RELEASING', 12, 4, 1814400);",
        )
        .await;
    fixture.list(SHOW, &["1", "2", "3"]).await;
    // Watched before episode 2 came out.
    fixture.watch("1", ON, WEEK - 1).await;
    let show = fixture.rail(2 * WEEK).await.remove(0);
    assert_eq!(show.next.unwrap().episode, episode("2"));
    assert_eq!((show.new, show.mode), (true, Some(Mode::Sub)));

    // Episode 3 is not out yet by the stored times, and is out a week later.
    fixture.watch("2", ON, WEEK + 2).await;
    assert!(!fixture.rail(2 * WEEK - 1).await[0].new);
    assert!(fixture.rail(2 * WEEK).await[0].new);

    // Once started, it is something to go on with.
    fixture.play(SHOW, "3", 30.0, 2 * WEEK + 1).await;
    assert!(!fixture.rail(2 * WEEK + 2).await[0].new);

    // Finished when the next one was already out: the user only has not come to it.
    let late = AnilistId(9);
    fixture
        .run(
            "INSERT INTO shows (anilist_id, next_airing_episode, next_airing_at)
             VALUES (9, 4, 1814400);",
        )
        .await;
    fixture.list(late, &["1", "2"]).await;
    let db = &fixture.database;
    db.mark_watched(late, &episode("1"), Mode::Sub, ON, WEEK + 1)
        .await
        .unwrap();
    let shows = fixture.rail(2 * WEEK + 3).await;
    let show = shows.into_iter().find(|show| show.anilist_id == late);
    assert!(!show.unwrap().new);
}

#[tokio::test]
async fn a_started_episode_keeps_the_mode_it_was_started_in() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let dub = Position {
        seconds: 600.0,
        duration: Some(1400.0),
        mode: Mode::Dub,
    };
    fixture.watch("1", ON, 10).await;
    db.put_position(SHOW, &episode("2"), dub, 20).await.unwrap();
    assert_eq!(fixture.rail(30).await[0].mode, Some(Mode::Dub));

    // Marks set by hand say nothing of the mode, and the started episode does.
    let other = AnilistId(9);
    let by_hand = episodes(&["1"]);
    db.set_watched(other, &by_hand, true, ON, 40).await.unwrap();
    db.put_position(other, &episode("2"), dub, 50)
        .await
        .unwrap();
    assert_eq!(fixture.rail(60).await[0].mode, Some(Mode::Dub));
}

#[tokio::test]
async fn an_episode_that_is_out_is_named_though_the_list_does_not_have_it() {
    const WEEK: i64 = 7 * DAY;
    let fixture = Fixture::new().await;
    fixture
        .run("INSERT INTO shows (anilist_id, status, episodes_total) VALUES (7, 'RELEASING', 12);")
        .await;
    fixture.list(SHOW, &["1", "2", "3", "4", "5"]).await;
    // Something else was watched later, and waits.
    fixture.watch("5", ON, WEEK).await;
    let other = AnilistId(8);
    fixture
        .database
        .mark_watched(other, &episode("1"), Mode::Sub, ON, WEEK + 1)
        .await
        .unwrap();

    // What the card says: the episode, whether the list has it, whether it is new, and what
    // the show waits for.
    let card = |shows: Vec<ContinueShow>| {
        let first = shows[0].anilist_id;
        let show = shows
            .into_iter()
            .find(|show| show.anilist_id == SHOW)
            .unwrap();
        let next = show.next.map(|next| (next.episode.0, next.listed));
        (first == SHOW, next, show.new, show.awaited)
    };
    let waits = |awaited| (false, None, false, awaited);
    let out = |number: &str, new| (true, Some((number.to_owned(), false)), new, None);

    // Nothing is known of what airs next.
    assert_eq!(card(fixture.rail(2 * WEEK).await), waits(None));

    // Episode 6 is still to come, then it is out.
    fixture.airs(6, 2 * WEEK).await;
    let awaited = Some(Airing {
        episode: 6,
        at: 2 * WEEK,
    });
    assert_eq!(card(fixture.rail(2 * WEEK - 1).await), waits(awaited));
    assert_eq!(card(fixture.rail(2 * WEEK).await), out("6", true));

    // What airs next is a later one, so 6 and 7 are out, and 6 is the one to go on with.
    fixture.airs(8, 4 * WEEK).await;
    assert_eq!(card(fixture.rail(3 * WEEK).await), out("6", true));

    // Stored long ago: what it names was watched already, so it says nothing.
    fixture.airs(4, WEEK).await;
    assert_eq!(card(fixture.rail(2 * WEEK).await), waits(None));

    // A show that is over has all its episodes out, and no airing to judge "new" by.
    fixture
        .run("UPDATE shows SET status = 'FINISHED', next_airing_episode = NULL, next_airing_at = NULL;")
        .await;
    assert_eq!(card(fixture.rail(2 * WEEK).await), out("6", false));
}

#[tokio::test]
async fn planned_shows_are_those_of_which_nothing_was_watched() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    for (id, status, at) in [
        (1, LibraryStatus::Planning, 10),
        (2, LibraryStatus::Planning, 30),
        (3, LibraryStatus::Planning, 20),
        (4, LibraryStatus::Watching, 40),
    ] {
        db.set_library_status(AnilistId(id), status, at)
            .await
            .unwrap();
    }
    fixture.play(AnilistId(3), "1", 60.0, 50).await;
    assert_eq!(
        db.planned_shows().await.unwrap(),
        [AnilistId(2), AnilistId(1)]
    );
}

#[tokio::test]
async fn old_ended_and_hidden_shows_are_not_in_continue_watching() {
    let fixture = Fixture::new().await;
    let now = 1000 * DAY;
    fixture.play(SHOW, "1", 60.0, now - 180 * DAY).await;
    assert_eq!(fixture.rail_text(now).await, ["7:1"]);
    assert!(fixture.rail_text(now + 1).await.is_empty());

    fixture.play(SHOW, "1", 60.0, now).await;
    for (status, listed) in [
        (LibraryStatus::Completed, false),
        (LibraryStatus::Dropped, false),
        (LibraryStatus::Paused, true),
    ] {
        fixture.put(status).await;
        assert_eq!(fixture.rail(now).await.len() == 1, listed, "{status:?}");
    }

    fixture
        .database
        .hide_from_continue(SHOW, now)
        .await
        .unwrap();
    assert!(fixture.rail(now).await.is_empty());
    fixture.play(SHOW, "1", 65.0, now + 1).await;
    assert_eq!(fixture.rail(now + 1).await.len(), 1);
}

#[tokio::test]
async fn the_list_of_the_mode_that_was_watched_counts() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    for (mode, numbers, at) in [(Mode::Sub, vec!["1", "2"], 1), (Mode::Dub, vec!["1"], 2)] {
        fixture.list_of(SHOW, Some(mode), &numbers, at).await;
    }
    fixture.watch("1", ON, 10).await;
    assert_eq!(fixture.rail_text(20).await, ["7:2"]);

    // A mark set by hand has no mode, and the newest list is the shorter one of the dub.
    let numbers = ["1", "2", "3"];
    fixture.list_of(SHOW, Some(Mode::Sub), &numbers, 1).await;
    let by_hand = episodes(&["2"]);
    db.set_watched(SHOW, &by_hand, true, ON, 11).await.unwrap();
    assert_eq!(fixture.rail_text(20).await, ["7:3"]);
}

#[tokio::test]
async fn each_scope_of_clearing_history_leaves_the_rest() {
    for (scope, left) in [
        (HistoryScope::Events, [0, 1, 1, 1]),
        (HistoryScope::Progress, [0, 0, 0, 1]),
        (HistoryScope::Searches, [1, 1, 1, 0]),
        (HistoryScope::All, [0, 0, 0, 0]),
    ] {
        let fixture = Fixture::new().await;
        let db = &fixture.database;
        fixture.watch("1", ON, 10).await;
        db.hide_from_continue(SHOW, 11).await.unwrap();
        db.remember_search("made-up", 12).await.unwrap();
        let event = HistoryEvent {
            anilist_id: SHOW,
            episode: episode("1"),
            started_at: 1,
            ended_at: 2,
            seconds_watched: 1.0,
            backend: "mpv".into(),
            was_local: false,
            mode: None,
        };
        db.add_history_event(&event).await.unwrap();

        db.clear_history(scope).await.unwrap();

        let counts = [
            fixture.count("SELECT count(*) FROM history_events").await,
            fixture.count("SELECT count(*) FROM watch_progress").await,
            fixture.count("SELECT count(*) FROM continue_hidden").await,
            fixture.count("SELECT count(*) FROM recent_searches").await,
        ];
        assert_eq!(counts, left, "{scope:?}");
        assert_eq!(fixture.state().await, (LibraryStatus::Watching, 1));
    }
}

#[tokio::test]
async fn the_newest_twenty_searches_are_kept_once_each() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    for number in 0..22 {
        db.remember_search(&format!("show {number}"), 5)
            .await
            .unwrap();
    }
    db.remember_search(" show 3 ", 6).await.unwrap();
    db.remember_search("  ", 7).await.unwrap();

    let searches = db.recent_searches().await.unwrap();
    assert_eq!(searches.len(), 20);
    assert_eq!(searches[..2], ["show 3", "show 21"]);
    assert!(!searches.contains(&"show 1".into()));
    db.forget_search("show 3").await.unwrap();
    assert_eq!(db.recent_searches().await.unwrap()[0], "show 21");
}

#[tokio::test]
async fn skip_times_are_kept_also_when_there_are_none() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let (id, first) = (MalId(3), episode("1"));
    assert_eq!(db.skip_times(id, &first).await.unwrap(), None);
    db.put_skip_times(id, &first, &[], 5).await.unwrap();
    assert_eq!(db.skip_times(id, &first).await.unwrap(), Some((vec![], 5)));

    let segment = StoredSegment {
        kind: SegmentKind::MixedOp,
        start: 1.5,
        end: 90.0,
        episode_length: 1420.0,
    };
    let segments = vec![segment];
    db.put_skip_times(id, &first, &segments, 6).await.unwrap();
    let stored = db.skip_times(id, &first).await.unwrap();
    assert_eq!(stored, Some((segments, 6)));

    fixture
        .run("UPDATE skip_times SET segments = 'rubbish'")
        .await;
    assert_eq!(db.skip_times(id, &first).await.unwrap(), None);
}

/// What the score dialog sends: only what the user changed.
fn details(score: Option<u32>, started_on: &str) -> LibraryPatch {
    LibraryPatch {
        score: Some(score),
        started_on: Some(Some(started_on.into())),
        ..LibraryPatch::default()
    }
}

#[tokio::test]
async fn an_entry_is_changed_only_when_something_really_changes() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let change = async |patch: &LibraryPatch, now| db.change_library_entry(SHOW, patch, now).await;

    // Details alone make no entry.
    assert!(!change(&details(Some(80), "2026-01-02"), 1).await.unwrap());
    assert_eq!(fixture.entry().await, None);

    fixture.put(LibraryStatus::Watching).await;
    assert!(change(&details(Some(80), "2026-01-02"), 10).await.unwrap());
    let kept = fixture.entry().await.unwrap();
    assert_eq!((kept.score, kept.updated_at), (Some(80), 10));
    assert_eq!(kept.started_on.as_deref(), Some("2026-01-02"));

    // The same again, and the status it already has, are no change.
    assert!(!change(&details(Some(80), "2026-01-02"), 20).await.unwrap());
    let same = LibraryPatch {
        status: Some(LibraryStatus::Watching),
        ..LibraryPatch::default()
    };
    assert!(!change(&same, 30).await.unwrap());
    assert!(!change(&LibraryPatch::default(), 40).await.unwrap());
    assert_eq!(fixture.entry().await.unwrap().updated_at, 10);

    // What is left out stays, and null takes away.
    let cleared = LibraryPatch {
        score: Some(None),
        rewatches: Some(2),
        notes: Some(Some("the harbour one".into())),
        ..LibraryPatch::default()
    };
    assert!(change(&cleared, 50).await.unwrap());
    let entry = fixture.entry().await.unwrap();
    assert_eq!(
        (entry.score, entry.rewatches, entry.updated_at),
        (None, 2, 50)
    );
    assert_eq!(entry.started_on.as_deref(), Some("2026-01-02"));
    assert_eq!(entry.notes.as_deref(), Some("the harbour one"));

    // Notes with nothing in them are no notes.
    let blank = LibraryPatch {
        notes: Some(Some("  \n".into())),
        ..LibraryPatch::default()
    };
    assert!(change(&blank, 60).await.unwrap());
    assert_eq!(fixture.entry().await.unwrap().notes, None);
}

#[tokio::test]
async fn an_entry_refuses_what_is_no_score_and_no_date() {
    let fixture = Fixture::new().await;
    fixture.put(LibraryStatus::Watching).await;
    for patch in [
        details(Some(101), "2026-01-02"),
        details(None, "2026-02-30"),
        details(None, "2026-13-01"),
        details(None, "2 January"),
        details(None, "2026-01-02 10:00"),
    ] {
        let refused = fixture.database.change_library_entry(SHOW, &patch, 9).await;
        assert!(
            matches!(refused, Err(StorageError::InvalidEntry { .. })),
            "{patch:?}"
        );
    }
    assert_eq!(fixture.entry().await.unwrap().updated_at, 5);
}

#[tokio::test]
async fn the_watchlist_is_listed_by_status_with_its_counts() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let put = async |id, status, now| db.set_library_status(AnilistId(id), status, now).await;
    put(1, LibraryStatus::Watching, 100).await.unwrap();
    put(2, LibraryStatus::Watching, 200).await.unwrap();
    put(3, LibraryStatus::Planning, 300).await.unwrap();
    fixture.play(AnilistId(1), "1", 30.0, 500).await;
    // A mark that was taken away says nothing about when the show was watched.
    let one = episodes(&["1"]);
    db.set_watched(AnilistId(2), &one, true, OFF, 600)
        .await
        .unwrap();
    db.set_watched(AnilistId(2), &one, false, OFF, 700)
        .await
        .unwrap();

    let list = db.library_list(LibraryStatus::Watching).await.unwrap();

    assert_eq!(
        list.counts,
        LibraryCounts {
            watching: 2,
            rewatching: 0,
            planning: 1,
            completed: 0,
            paused: 0,
            dropped: 0,
        }
    );
    let rows: Vec<(u32, Option<i64>)> = list
        .entries
        .iter()
        .map(|row| (row.anilist_id.0, row.last_watched_at))
        .collect();
    // The one added last comes first.
    assert_eq!(rows, [(2, None), (1, Some(500))]);
    assert_eq!(list.entries[1].entry.status, LibraryStatus::Watching);
}

#[tokio::test]
async fn the_next_episode_of_a_listed_show_follows_continue_watching() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let up = async || {
        let mut found = db.up_next(&[SHOW], 1_000).await.unwrap();
        found.pop().unwrap()
    };
    let listed = |up: UpNext| up.next.map(|next| (next.episode.0, next.listed));

    // Nothing is known of it.
    assert_eq!(listed(up().await), None);
    fixture.list(SHOW, &["1", "2", "3"]).await;
    assert_eq!(listed(up().await), Some(("1".into(), true)));

    fixture.watch("1", ON, 10).await;
    assert_eq!(listed(up().await), Some(("2".into(), true)));
    fixture.play(SHOW, "2", 30.0, 20).await;
    let started = up().await.next.unwrap();
    assert_eq!((started.episode.0.as_str(), started.seconds), ("2", 30.0));

    // With the marks cleared, the count of the list still says how far the show was.
    db.clear_history(HistoryScope::Progress).await.unwrap();
    assert_eq!(listed(up().await), Some(("2".into(), true)));

    // After the last one there is nothing.
    for number in ["2", "3"] {
        fixture.watch(number, ON, 30).await;
    }
    assert_eq!(listed(up().await), None);
}

/// Show 7 has two episodes and is over.
async fn short_show() -> Fixture {
    let fixture = Fixture::new().await;
    fixture
        .run("INSERT INTO shows (anilist_id, status, episodes_total) VALUES (7, 'FINISHED', 2)")
        .await;
    fixture
}

#[tokio::test]
async fn a_show_watched_again_begins_anew_and_comes_back_with_one_more() {
    let fixture = short_show().await;
    let db = &fixture.database;
    for number in ["1", "2"] {
        fixture.watch(number, ON, 100 * DAY).await;
    }
    let first = fixture.entry().await.unwrap();
    assert_eq!(first.status, LibraryStatus::Completed);

    fixture.put(LibraryStatus::Rewatching).await;
    assert_eq!(fixture.state().await, (LibraryStatus::Rewatching, 0));
    let counts = db.library_list(LibraryStatus::Rewatching).await.unwrap();
    assert_eq!((counts.counts.rewatching, counts.counts.completed), (1, 0));
    let watch = async |number| {
        db.mark_watched(SHOW, &episode(number), Mode::Sub, ON, 200 * DAY)
            .await
            .unwrap()
            .finished
    };
    assert!(!watch("1").await);
    assert_eq!(fixture.state().await, (LibraryStatus::Rewatching, 1));
    assert!(watch("2").await);

    let entry = fixture.entry().await.unwrap();
    assert_eq!(fixture.state().await, (LibraryStatus::Completed, 2));
    assert_eq!(entry.rewatches, 1);
    // The dates are those of the first time.
    assert_eq!(
        (entry.started_on, entry.finished_on),
        (first.started_on, first.finished_on)
    );
}

#[tokio::test]
async fn a_count_set_by_hand_moves_the_marks() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    fixture.put(LibraryStatus::Watching).await;
    let set = async |progress, now| {
        let patch = LibraryPatch {
            progress: Some(progress),
            ..Default::default()
        };
        db.change_library_entry(SHOW, &patch, now).await.unwrap()
    };
    let marks = async || {
        let rows = db.show_progress(SHOW).await.unwrap();
        let watched = rows.iter().filter(|(_, row)| row.watched);
        let mut watched: Vec<_> = watched.map(|(episode, _)| episode.0.clone()).collect();
        watched.sort();
        watched
    };

    assert!(set(3, 10).await);
    assert_eq!((fixture.state().await.1, marks().await.len()), (3, 3));
    fixture.watch("2.5", ON, 11).await;
    assert!(set(2, 12).await);
    assert_eq!(fixture.state().await.1, 2);
    assert_eq!(marks().await, ["1", "2"]);
    assert!(!set(2, 13).await);
    assert_eq!(fixture.entry().await.unwrap().updated_at, 12);
}

#[tokio::test]
async fn collections_are_made_filled_and_deleted() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    fixture.put(LibraryStatus::Planning).await;
    let into = async |names: &[&str]| {
        let patch = LibraryPatch {
            collections: Some(names.iter().map(|name| (*name).into()).collect()),
            ..Default::default()
        };
        db.change_library_entry(SHOW, &patch, 10).await.unwrap()
    };
    let there = async || {
        let all = db.collections().await.unwrap();
        let all = all.into_iter().map(|one| (one.name, one.shows));
        all.collect::<Vec<_>>()
    };

    assert!(db.add_collection(" Rainy days ", 1).await.unwrap());
    assert!(!db.add_collection("Rainy days", 2).await.unwrap());
    assert!(db.add_collection(" ", 2).await.is_err());
    assert!(into(&["Rainy days", " Autumn", ""]).await);
    assert_eq!(
        there().await,
        [("Autumn".into(), 1), ("Rainy days".into(), 1)]
    );
    let listed = db.collection_list("Autumn").await.unwrap();
    assert_eq!(listed.entries.len(), 1);
    assert_eq!(listed.counts.planning, 1);

    assert!(into(&["Autumn"]).await);
    assert_eq!(there().await[1], ("Rainy days".into(), 0));
    db.delete_collection("Autumn").await.unwrap();
    let entry = fixture.entry().await.unwrap();
    assert_eq!(
        (entry.status, entry.collections),
        (LibraryStatus::Planning, vec![])
    );

    // Off its list, off its collections.
    into(&["Rainy days"]).await;
    db.remove_from_library(SHOW, false).await.unwrap();
    assert_eq!(there().await, [("Rainy days".into(), 0)]);
}

#[tokio::test]
async fn a_custom_list_that_is_gone_there_goes_here_and_ones_own_stays() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    db.add_collection("Mine", 1).await.unwrap();
    let there = async |names: &[&str]| {
        let names: Vec<String> = names.iter().map(|name| (*name).into()).collect();
        db.collections_on_anilist(&names, 5).await.unwrap();
        let all = db.collections().await.unwrap();
        let all = all.into_iter().map(|one| (one.name, one.on_anilist));
        all.collect::<Vec<_>>()
    };

    let one = |name: &str, on_anilist| (name.to_owned(), on_anilist);
    assert_eq!(
        there(&["Theirs", "Both"]).await,
        [one("Both", true), one("Mine", false), one("Theirs", true)]
    );
    assert_eq!(
        there(&["Both"]).await,
        [one("Both", true), one("Mine", false)]
    );
}

#[tokio::test]
async fn a_value_that_cannot_be_is_refused_by_its_name() {
    let fixture = Fixture::new().await;
    let long = "x".repeat(1025);
    let patches = [
        LibraryPatch {
            priority: Some(3),
            ..Default::default()
        },
        LibraryPatch {
            tags: Some(vec![long.clone()]),
            ..Default::default()
        },
        LibraryPatch {
            collections: Some(vec![long]),
            ..Default::default()
        },
        LibraryPatch {
            progress: Some(100_001),
            ..Default::default()
        },
    ];
    for (patch, expected) in patches
        .iter()
        .zip(["priority", "tags", "collections", "progress"])
    {
        let refused = fixture.database.change_library_entry(SHOW, patch, 1).await;
        assert!(
            matches!(refused, Err(StorageError::InvalidEntry { field }) if field == expected),
            "{expected}"
        );
    }
}

#[tokio::test]
async fn two_changes_within_a_second_can_be_told_apart() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let mut times = Vec::new();
    // The last one with a clock that was set back.
    for (progress, now) in [(1, 50), (2, 50), (2, 50), (3, 40)] {
        let patch = LibraryPatch {
            status: Some(LibraryStatus::Watching),
            progress: Some(progress),
            ..Default::default()
        };
        db.change_library_entry(SHOW, &patch, now).await.unwrap();
        times.push(db.library_entry(SHOW).await.unwrap().unwrap().updated_at);
    }

    assert_eq!(times, [50, 51, 51, 52]);
}

#[tokio::test]
async fn nothing_follows_an_episode_that_is_no_number() {
    let fixture = Fixture::new().await;
    fixture.watch("special", ON, 10).await;
    fixture
        .run("INSERT OR IGNORE INTO shows (anilist_id) VALUES (7)")
        .await;
    fixture.airs(5, 1_000).await;
    let shows = fixture.database.continue_watching(20, 100).await.unwrap();
    assert!(shows.iter().all(|show| show.next.is_none()), "{shows:?}");
}
