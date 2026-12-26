// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use moonreel_common::ids::{AnilistId, EpisodeNumber, SourceRef, SourceRefKind, SourceShow};
use moonreel_storage::settings::{SettingsDefaults, SettingsStore};
use moonreel_storage::{
    AnicliHistory, Database, FileHidden, Guess, ImportSummary, LibraryEntry, LibraryFile,
    LibraryRules, LibraryStatus, SkipReason, StorageError, Word, history_file,
};
use serde_json::{Value, json};
use sqlx::ConnectOptions;
use sqlx::sqlite::SqliteConnectOptions;
use tempfile::TempDir;

/// Later than every time the tests store.
const NOW: i64 = 1_800_000_000;

struct Library {
    folder: TempDir,
    database: Database,
}

impl Library {
    async fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let database = Database::open(&folder.path().join("test.db"))
            .await
            .unwrap();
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

    async fn text(&self, sql: &'static str) -> String {
        let mut plain = self.plain().await;
        sqlx::query_scalar(sql).fetch_one(&mut plain).await.unwrap()
    }

    async fn export(&self) -> LibraryFile {
        self.database.export_library(NOW).await.unwrap()
    }

    async fn import(&self, file: &LibraryFile) -> ImportSummary {
        self.database.import_library(file, NOW).await.unwrap()
    }

    async fn entry(&self, id: u32) -> Option<LibraryEntry> {
        self.database.library_entry(AnilistId(id)).await.unwrap()
    }
}

/// One of everything an export holds, with every field set.
const FULL: &str = "
    INSERT INTO shows (anilist_id, mal_id, title_romaji) VALUES
      (1, 11, 'First'), (2, NULL, 'Second');
    INSERT INTO shows (anilist_id, title_english) VALUES (3, 'Third');
    INSERT INTO library_entries VALUES
      (1, 'completed', 2, 80, '2025-01-02', '2025-02-03', 1, 'A note.', 1000, 2000);
    INSERT INTO library_entries (anilist_id, status, created_at, updated_at)
      VALUES (3, 'planning', 1500, 1500);
    INSERT INTO watch_progress VALUES
      (1, '1', 1, 0, 1400, 1, 1100, 'sub', 1100),
      (1, '2', 2, 0, NULL, 1, 1200, NULL, 1200),
      (2, '12.5', 12.5, 300.5, 1400, 0, NULL, 'dub', 1300);
    INSERT INTO history_events
      (anilist_id, episode, started_at, ended_at, seconds_watched, backend, was_local, mode)
      VALUES (1, '1', 1000, 1100, 90.5, 'mpv', 1, 'sub'),
             (2, '12.5', 1250, NULL, 300, 'embedded', 0, NULL);
    INSERT INTO continue_hidden VALUES (2, 1400);
";

/// A file that says of show 7 what the test gives.
fn file(entries: Value, progress: Value) -> LibraryFile {
    let value = json!({
        "format": "moonreel-library",
        "version": 1,
        "exported_at": "2026-01-01T00:00:00Z",
        "entries": entries,
        "progress": progress,
    });
    LibraryFile::parse(value.to_string().as_bytes()).unwrap()
}

#[tokio::test]
async fn an_export_read_into_an_empty_library_gives_the_same_export() {
    let from = Library::new().await;
    from.run(FULL).await;
    let exported = from.export().await;
    let path = from.folder.path().join("library.json");
    exported.write(&path).unwrap();
    let read = LibraryFile::read(&path).unwrap();
    assert_eq!(read, exported);

    let into = Library::new().await;
    let summary = into.import(&read).await;

    let expected = ImportSummary {
        added: 2,
        updated: 0,
        episodes: 3,
        history: 2,
        hidden: 1,
    };
    assert_eq!(summary, expected);
    assert_eq!(into.export().await, exported);
}

#[tokio::test]
async fn a_second_import_changes_nothing() {
    let from = Library::new().await;
    from.run(FULL).await;
    let exported = from.export().await;

    // Also into a library that has its own word on the same shows.
    let into = Library::new().await;
    into.run(
        "INSERT INTO library_entries (anilist_id, status, progress, notes, created_at, updated_at)
           VALUES (1, 'watching', 1, 'Mine.', 500, 600);
         INSERT INTO watch_progress VALUES (2, '12.5', 12.5, 10, NULL, 0, NULL, NULL, 50);",
    )
    .await;
    into.import(&exported).await;
    let first = into.export().await;

    let summary = into
        .database
        .import_library(&exported, NOW + 100)
        .await
        .unwrap();

    assert_eq!(summary, ImportSummary::default());
    assert_eq!(into.export().await, first);
}

#[tokio::test]
async fn what_is_here_stays_and_the_file_fills_the_gaps() {
    let library = Library::new().await;
    library
        .run(
            "INSERT INTO library_entries VALUES
               (7, 'paused', 4, 60, '2025-03-01', NULL, 2, 'Mine.', 1000, 2000);",
        )
        .await;
    let theirs = json!([{
        "anilist_id": 7, "status": "watching", "progress": 3, "score": 90,
        "started_on": "2025-01-01", "finished_on": "2025-05-05", "rewatches": 1,
        "notes": "Theirs.", "added_at": 500, "updated_at": 5000,
    }]);

    let summary = library.import(&file(theirs, json!([]))).await;

    assert_eq!(summary.updated, 1);
    let expected = LibraryEntry {
        status: LibraryStatus::Paused,
        progress: 4,
        score: Some(60),
        started_on: Some("2025-01-01".into()),
        finished_on: Some("2025-05-05".into()),
        rewatches: 2,
        notes: Some("Mine.\n\nTheirs.".into()),
        created_at: 500,
        updated_at: NOW,
    };
    assert_eq!(library.entry(7).await, Some(expected));
}

#[tokio::test]
async fn the_list_follows_the_side_that_got_further() {
    use LibraryStatus::{Completed, Dropped, Paused, Planning, Watching};
    // Here, in the file, and what it is after the import.
    let cases = [
        ((Watching, 3), (Completed, 12), Completed),
        ((Planning, 0), (Watching, 2), Watching),
        ((Completed, 12), (Watching, 13), Completed),
        ((Dropped, 2), (Watching, 5), Dropped),
        ((Dropped, 2), (Completed, 12), Completed),
        ((Paused, 5), (Watching, 5), Paused),
        ((Watching, 8), (Completed, 6), Watching),
        ((Watching, 12), (Completed, 12), Completed),
        ((Watching, 0), (Dropped, 0), Dropped),
        ((Planning, 0), (Dropped, 0), Planning),
        ((Watching, 5), (Paused, 5), Watching),
        ((Paused, 5), (Completed, 5), Paused),
    ];
    for ((here, count), (there, other), expected) in cases {
        let library = Library::new().await;
        let ours = json!([{"anilist_id": 7, "status": here, "progress": count}]);
        library.import(&file(ours, json!([]))).await;
        let theirs = json!([{"anilist_id": 7, "status": there, "progress": other}]);

        library.import(&file(theirs, json!([]))).await;

        let entry = library.entry(7).await.unwrap();
        assert_eq!(
            entry.status, expected,
            "{here:?} {count}, {there:?} {other}"
        );
        assert_eq!(entry.progress, count.max(other));
    }
}

#[tokio::test]
async fn a_change_time_moves_only_for_a_change() {
    let library = Library::new().await;
    library
        .run(
            "INSERT INTO library_entries (anilist_id, status, progress, created_at, updated_at)
               VALUES (7, 'watching', 4, 1000, 2000);",
        )
        .await;
    // Added earlier there, and otherwise behind.
    let theirs = json!([{
        "anilist_id": 7, "status": "planning", "progress": 1, "added_at": 500,
    }]);

    let summary = library.import(&file(theirs, json!([]))).await;

    assert_eq!(summary, ImportSummary::default());
    let entry = library.entry(7).await.unwrap();
    assert_eq!((entry.created_at, entry.updated_at), (500, 2000));
}

#[tokio::test]
async fn a_mark_is_never_taken_away_and_the_newer_position_wins() {
    let library = Library::new().await;
    library
        .run(
            "INSERT INTO watch_progress VALUES
               (7, '1', 1, 0, 1400, 1, 100, 'sub', 100),
               (7, '2', 2, 50, 1400, 0, NULL, 'sub', 5000),
               (7, '3', 3, 60, NULL, 0, NULL, NULL, 100),
               (7, '4', 4, 70, 1400, 0, NULL, 'sub', 300);",
        )
        .await;
    let theirs = json!([
        {"anilist_id": 7, "episode": "1", "watched": false, "position_s": 9, "updated_at": 900},
        {"anilist_id": 7, "episode": "2", "position_s": 99, "updated_at": 200},
        {"anilist_id": 7, "episode": "3", "position_s": 80, "duration_s": 1400, "mode": "dub",
         "updated_at": 900},
        {"anilist_id": 7, "episode": "4", "position_s": 1, "updated_at": 300},
    ]);

    let summary = library.import(&file(json!([]), theirs)).await;

    // The first and the third changed.
    assert_eq!(summary.episodes, 2);
    let rows: Vec<_> = library
        .export()
        .await
        .progress
        .into_iter()
        .map(|row| (row.episode, row.watched, row.watched_at, row.position_s))
        .collect();
    let expected = [
        ("1".to_owned(), true, Some(100), 9.0),
        ("2".to_owned(), false, None, 50.0),
        ("3".to_owned(), false, None, 80.0),
        ("4".to_owned(), false, None, 70.0),
    ];
    assert_eq!(rows, expected);
}

#[tokio::test]
async fn a_time_that_has_not_come_yet_is_not_believed() {
    let library = Library::new().await;
    library
        .run("INSERT INTO watch_progress VALUES (7, '1', 1, 50, 1400, 0, NULL, 'sub', 5000);")
        .await;
    // From a computer whose clock runs ahead.
    let later = NOW + 86_400;
    let mut theirs = file(
        json!([]),
        json!([
            {"anilist_id": 7, "episode": "1", "position_s": 9, "updated_at": later},
            {"anilist_id": 7, "episode": "2", "watched": true, "updated_at": later},
        ]),
    );
    theirs.hidden = vec![FileHidden {
        anilist_id: 7,
        hidden_at: later,
    }];

    library.import(&theirs).await;

    // The position here stays, and what is new counts as of now.
    let after = library.export().await;
    let rows: Vec<_> = after
        .progress
        .iter()
        .map(|row| {
            (
                row.episode.as_str(),
                row.position_s,
                row.watched_at,
                row.updated_at,
            )
        })
        .collect();
    assert_eq!(rows, [("1", 50.0, None, 5000), ("2", 0.0, Some(NOW), NOW)]);
    assert_eq!(after.hidden[0].hidden_at, NOW);
    let summary = library
        .database
        .import_library(&theirs, NOW + 100)
        .await
        .unwrap();
    assert_eq!(summary, ImportSummary::default());
}

#[tokio::test]
async fn new_marks_advance_an_entry_that_is_here() {
    let library = Library::new().await;
    library
        .run(
            "INSERT INTO library_entries (anilist_id, status, progress, created_at, updated_at)
               VALUES (7, 'planning', 0, 1000, 2000);",
        )
        .await;
    let marks = json!([
        {"anilist_id": 7, "episode": "1", "watched": true, "updated_at": 100},
        {"anilist_id": 7, "episode": "2", "watched": true, "updated_at": 200},
    ]);

    let summary = library.import(&file(json!([]), marks)).await;

    assert_eq!((summary.episodes, summary.updated), (2, 1));
    let entry = library.entry(7).await.unwrap();
    assert_eq!((entry.status, entry.progress), (LibraryStatus::Watching, 2));
}

#[tokio::test]
async fn a_new_entry_keeps_the_count_of_the_file() {
    // Watched again from the start: the marks of the first time stay.
    let library = Library::new().await;
    let entries = json!([{"anilist_id": 7, "status": "watching", "progress": 0}]);
    let marks = json!([{"anilist_id": 7, "episode": "1", "watched": true, "updated_at": 100}]);

    library.import(&file(entries, marks)).await;

    assert_eq!(library.entry(7).await.unwrap().progress, 0);
}

#[tokio::test]
async fn a_history_row_is_added_once_and_a_later_removal_wins() {
    let library = Library::new().await;
    library.run(FULL).await;
    let mut theirs = library.export().await;
    theirs.history[0].seconds_watched = 5.0;
    let mut other = theirs.history[0].clone();
    other.started_at = 9000;
    // Left out by an older file, and a player this build does not know.
    other.backend = None;
    other.mode = None;
    theirs.history.push(other.clone());
    other.started_at = 9001;
    other.backend = Some("some other player".into());
    theirs.history.push(other);
    theirs.hidden[0].hidden_at = 100;

    let summary = library.import(&theirs).await;

    assert_eq!((summary.history, summary.hidden), (2, 0));
    let after = library.export().await;
    assert_eq!(after.history.len(), 4);
    let players: Vec<_> = after
        .history
        .iter()
        .filter(|sitting| sitting.started_at >= 9000)
        .map(|sitting| sitting.backend.as_deref().unwrap())
        .collect();
    assert_eq!(players, ["unknown", "unknown"]);
    let first = after
        .history
        .iter()
        .find(|sitting| sitting.started_at == 1000);
    assert_eq!(first.unwrap().seconds_watched, 90.5);
    assert_eq!(after.hidden[0].hidden_at, 1400);
}

#[tokio::test]
async fn an_older_file_without_the_later_fields_is_read() {
    let value = json!({
        "format": "moonreel-library",
        "version": 1,
        "exported_at": "2026-01-01T00:00:00Z",
        "entries": [{"anilist_id": 7, "status": "planning"}],
        "history": [{"anilist_id": 7, "episode": "1", "started_at": 100}],
    });
    let read = LibraryFile::parse(value.to_string().as_bytes()).unwrap();
    let library = Library::new().await;

    let summary = library.import(&read).await;

    assert_eq!((summary.added, summary.history), (1, 1));
}

#[tokio::test]
async fn a_file_that_cannot_be_right_is_refused() {
    let entry = |fields: Value| {
        let mut entry = json!({"anilist_id": 7, "status": "planning"});
        for (key, value) in fields.as_object().unwrap() {
            entry[key] = value.clone();
        }
        json!({"format": "moonreel-library", "version": 1, "exported_at": "", "entries": [entry]})
    };
    let row = |list: &str, row: Value| json!({"format": "moonreel-library", "version": 1, "exported_at": "", list: [row]});
    let long = "x".repeat(2 * 1024 * 1024);
    let cases = [
        json!("not an object"),
        json!({"format": "something else", "version": 1, "exported_at": ""}),
        json!({"format": "moonreel-library", "exported_at": ""}),
        json!({"format": "moonreel-library", "version": 0, "exported_at": ""}),
        entry(json!({"anilist_id": 0})),
        entry(json!({"anilist_id": -1})),
        entry(json!({"mal_id": 0})),
        entry(json!({"status": "hoarding"})),
        entry(json!({"score": 101})),
        entry(json!({"progress": 4_000_000})),
        entry(json!({"rewatches": 4_000_000_u32})),
        entry(json!({"notes": long})),
        entry(json!({"title": long})),
        entry(json!({"updated_at": -1})),
        row(
            "progress",
            json!({"anilist_id": 7, "episode": "", "updated_at": 1}),
        ),
        row(
            "progress",
            json!({"anilist_id": 7, "episode": "1\n2", "updated_at": 1}),
        ),
        row(
            "progress",
            json!({"anilist_id": 7, "episode": "1", "updated_at": 9_999_999_999_u64}),
        ),
        row(
            "progress",
            json!({"anilist_id": 7, "episode": "1", "position_s": -1, "updated_at": 1}),
        ),
        row(
            "history",
            json!({"anilist_id": 7, "episode": "1", "started_at": -5}),
        ),
        row("hidden", json!({"anilist_id": 0, "hidden_at": 1})),
    ];
    for case in cases {
        let refused = LibraryFile::parse(case.to_string().as_bytes());
        assert!(
            matches!(refused, Err(StorageError::ImportInvalid { .. })),
            "{}",
            &case.to_string().chars().take(200).collect::<String>()
        );
    }
    assert!(LibraryFile::parse(b"{ not json").is_err());
}

#[tokio::test]
async fn a_file_from_a_newer_version_is_named_as_such() {
    // Whatever else is in it.
    let newer = json!({"format": "moonreel-library", "version": 2, "entries": "another shape"});

    let refused = LibraryFile::parse(newer.to_string().as_bytes());

    assert!(matches!(
        refused,
        Err(StorageError::ImportNewer { found: 2 })
    ));
}

#[tokio::test]
async fn a_date_that_does_not_exist_leaves_the_library_as_it_was() {
    let library = Library::new().await;
    let entries = json!([
        {"anilist_id": 1, "status": "planning"},
        {"anilist_id": 2, "status": "completed", "finished_on": "2026-02-30"},
    ]);
    let marks = json!([{"anilist_id": 1, "episode": "1", "watched": true, "updated_at": 100}]);

    let refused = library
        .database
        .import_library(&file(entries, marks), NOW)
        .await;

    assert!(matches!(refused, Err(StorageError::ImportInvalid { .. })));
    assert_eq!(library.export().await, Library::new().await.export().await);
}

#[test]
fn a_folder_or_a_too_large_file_is_not_read() {
    let folder = TempDir::new().unwrap();
    let refused = LibraryFile::read(folder.path());
    assert!(matches!(refused, Err(StorageError::ImportUnreadable(_))));

    // Holes, not content: nothing of it is written.
    let large = folder.path().join("large.json");
    let file = std::fs::File::create(&large).unwrap();
    file.set_len(65 * 1024 * 1024).unwrap();
    let refused = LibraryFile::read(&large);
    assert!(matches!(refused, Err(StorageError::ImportInvalid { .. })));
}

#[tokio::test]
async fn an_export_that_fails_leaves_the_older_file() {
    let library = Library::new().await;
    let folder = library.folder.path();
    let exported = library.export().await;

    // A folder cannot be written over.
    let taken = folder.join("taken.json");
    std::fs::create_dir(&taken).unwrap();
    let failed = exported.write(&taken);
    assert!(matches!(failed, Err(StorageError::ExportFailed { .. })));
    assert!(taken.is_dir());
    let leftovers = std::fs::read_dir(folder)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|item| item.file_name().to_string_lossy().starts_with(".tmp"))
        .count();
    assert_eq!(leftovers, 0);
}

/// A search result whose AniList ID was guessed from its title, at the time 1000.
async fn guessed(library: &Library, id: u32) -> SourceShow {
    let show = SourceShow {
        source_ref: SourceRef {
            provider: "p".into(),
            kind: SourceRefKind::Fallback {
                query: "show".into(),
                index: id,
                title: "A show".into(),
            },
        },
        title: "A show".into(),
        anilist_id: None,
        local_id: None,
        mal_id: None,
    };
    let guess = Guess {
        confidence: 0.7,
        needs_check: true,
    };
    library
        .database
        .remember_guess(AnilistId(id), &show, guess, 1000)
        .await
        .unwrap();
    show
}

/// The source names another ID for the result than the one that was guessed.
async fn corrected(library: &Library, show: &SourceShow, from: u32, to: u32) {
    let rules = LibraryRules {
        auto_add: true,
        auto_complete: true,
    };
    let moved = library
        .database
        .move_show(
            AnilistId(from),
            AnilistId(to),
            "p",
            Word::Source(show),
            rules,
            NOW,
        )
        .await
        .unwrap();
    assert!(moved);
    let address = library.database.latest_source(AnilistId(to)).await.unwrap();
    assert!(address.is_some());
}

/// At an equal count, only an entry that nobody has said anything about takes the list of the
/// file: one as ani-cli's history makes it.
#[tokio::test]
async fn an_entry_that_says_something_keeps_its_list_at_an_equal_count() {
    for own in [
        json!({"started_on": "2025-01-01"}),
        json!({"finished_on": "2025-01-01"}),
        json!({"rewatches": 1}),
        json!({"score": 80}),
        json!({"notes": "A note."}),
        // Changed since it was added.
        json!({"added_at": 1000, "updated_at": 2000}),
    ] {
        let library = Library::new().await;
        let mut ours = json!({"anilist_id": 7, "status": "watching", "progress": 12});
        ours.as_object_mut()
            .unwrap()
            .extend(own.as_object().unwrap().clone());
        library.import(&file(json!([ours]), json!([]))).await;
        let theirs = json!([{"anilist_id": 7, "status": "completed", "progress": 12}]);

        library.import(&file(theirs, json!([]))).await;

        let entry = library.entry(7).await.unwrap();
        assert_eq!(entry.status, LibraryStatus::Watching, "{own}");
    }
}

#[tokio::test]
async fn an_older_export_does_not_undo_a_status_set_back_by_hand() {
    let library = Library::new().await;
    let database = &library.database;
    let id = AnilistId(7);
    database
        .set_library_status(id, LibraryStatus::Dropped, 100)
        .await
        .unwrap();
    let export = library.export().await;
    database
        .set_library_status(id, LibraryStatus::Watching, 200)
        .await
        .unwrap();

    library.import(&export).await;

    let entry = library.entry(7).await.unwrap();
    assert_eq!(entry.status, LibraryStatus::Watching);
}

#[tokio::test]
async fn a_show_finished_in_an_export_is_finished_whichever_import_comes_first() {
    // ani-cli's history names show 101 at episode 5, and the export has it completed.
    let finished = file(
        json!([{"anilist_id": 101, "status": "completed", "progress": 5, "score": 80,
                "finished_on": "2025-02-03"}]),
        json!([]),
    );
    for history_first in [true, false] {
        let cli = Cli::new(Some(HISTORY)).await;
        if history_first {
            cli.history.import(true, NOW).await.unwrap();
            cli.library.import(&finished).await;
        } else {
            cli.library.import(&finished).await;
            cli.history.import(true, NOW).await.unwrap();
        }

        let entry = cli.library.entry(101).await.unwrap();
        assert_eq!(
            (entry.status, entry.progress),
            (LibraryStatus::Completed, 5),
            "history first: {history_first}"
        );
    }
}

#[tokio::test]
async fn what_an_import_brings_stays_when_a_guess_is_corrected() {
    let library = Library::new().await;
    let show = guessed(&library, 7).await;
    // All of it is dated after the guess.
    let entries = json!([{"anilist_id": 7, "status": "watching", "progress": 1,
                          "added_at": 2000, "updated_at": 2000}]);
    let marks = json!([{"anilist_id": 7, "episode": "1", "watched": true, "updated_at": 2000}]);
    library.import(&file(entries, marks)).await;

    corrected(&library, &show, 7, 8).await;

    assert!(library.entry(8).await.is_none());
    assert_eq!(library.entry(7).await.unwrap().progress, 1);
    let rows = library.export().await.progress;
    assert_eq!(
        rows.iter().map(|row| row.anilist_id).collect::<Vec<_>>(),
        [7]
    );
}

#[tokio::test]
async fn choosing_the_guessed_match_again_keeps_what_an_import_brought() {
    let library = Library::new().await;
    guessed(&library, 7).await;
    let marks = json!([{"anilist_id": 7, "episode": "1", "watched": true, "updated_at": 2000}]);
    library.import(&file(json!([]), marks)).await;
    let database = &library.database;
    let present = database.latest_source(AnilistId(7)).await.unwrap().unwrap();

    database
        .choose_source(AnilistId(7), &present)
        .await
        .unwrap();
    let rules = LibraryRules {
        auto_add: true,
        auto_complete: true,
    };
    let moved = database
        .move_show(AnilistId(7), AnilistId(8), "p", Word::User, rules, NOW)
        .await
        .unwrap();

    assert!(moved);
    let rows = library.export().await.progress;
    assert_eq!(
        rows.iter().map(|row| row.anilist_id).collect::<Vec<_>>(),
        [7]
    );
}

/// An import that brings nothing new says nothing about where a row came from: one's own export
/// holds what was recorded under the guess.
#[tokio::test]
async fn reading_ones_own_export_does_not_settle_a_guess() {
    let library = Library::new().await;
    let show = guessed(&library, 7).await;
    library
        .run("INSERT INTO watch_progress VALUES (7, '1', 1, 5, 10, 0, NULL, NULL, 2000);")
        .await;
    let own = library.export().await;
    library.import(&own).await;

    corrected(&library, &show, 7, 8).await;

    let rows = library.export().await.progress;
    assert_eq!(
        rows.iter().map(|row| row.anilist_id).collect::<Vec<_>>(),
        [8]
    );
}

#[tokio::test]
async fn what_ani_clis_history_brings_stays_when_a_guess_is_corrected() {
    let cli = Cli::new(Some(HISTORY)).await;
    let show = guessed(&cli.library, 101).await;
    cli.history.import(true, NOW).await.unwrap();

    corrected(&cli.library, &show, 101, 8).await;

    assert!(cli.library.entry(8).await.is_none());
    assert_eq!(cli.library.entry(101).await.unwrap().progress, 5);
}

/// The text is logged, and no path outside Moonreel's own folders is (docs/10, Logs).
#[cfg(unix)]
#[tokio::test]
async fn a_failed_write_does_not_say_where() {
    use std::os::unix::fs::PermissionsExt;
    let library = Library::new().await;
    let exported = library.export().await;
    let locked = library.folder.path().join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();

    let failed = exported.write(&locked.join("library.json")).unwrap_err();

    assert!(matches!(failed, StorageError::ExportFailed { .. }));
    assert!(!failed.to_string().contains("locked"), "{failed}");
}

/// ani-cli's history with every kind of line. The last line is the newest one.
const HISTORY: &[u8] = b"3\tal:101\tFirst show\r\n\
\n\
12\tabcDEF123\tFrom another source\n\
4\tal:102:provider-id\tSecond show\n\
7.5\tal:103\tThird\tshow\n\
x\tal:104\tNo number\n\
only two\tfields\n\
5\tal:101\tFirst show, renamed\n\
0\tal:105\tNot begun\n";

struct Cli {
    library: Library,
    settings: Arc<SettingsStore>,
    file: PathBuf,
    history: AnicliHistory,
}

impl Cli {
    async fn new(content: Option<&[u8]>) -> Self {
        let library = Library::new().await;
        // Never the history of the one who runs the tests.
        let file = library.folder.path().join("ani-cli").join("ani-hsts");
        if let Some(content) = content {
            std::fs::create_dir(file.parent().unwrap()).unwrap();
            std::fs::write(&file, content).unwrap();
        }
        let defaults = SettingsDefaults {
            downloads_folder: library.folder.path().display().to_string(),
            pre_release: false,
        };
        let settings = SettingsStore::load(library.database.clone(), defaults)
            .await
            .unwrap();
        let settings = Arc::new(settings);
        let history = AnicliHistory::new(file.clone(), library.database.clone(), settings.clone());
        Self {
            library,
            settings,
            file,
            history,
        }
    }

    async fn write_back(&self) {
        let on = json!(true);
        self.settings
            .set("library.anicli_writeback", &on)
            .await
            .unwrap();
    }

    async fn watched(&self, id: u32, episode: &str) {
        let episode = EpisodeNumber(episode.into());
        self.history.watched(AnilistId(id), &[episode]).await;
    }

    /// What the source calls the show.
    async fn source_title(&self, id: u32, title: &str) {
        let show = SourceShow {
            source_ref: SourceRef {
                provider: "made-up".into(),
                kind: SourceRefKind::Bridge {
                    token: id.to_string(),
                },
            },
            title: title.into(),
            anilist_id: None,
            local_id: None,
            mal_id: None,
        };
        let address = &show.source_ref;
        let database = &self.library.database;
        let kept = database.replace_source(AnilistId(id), &show, Some(address), 1);
        assert!(kept.await.unwrap());
    }

    fn content(&self) -> Vec<u8> {
        std::fs::read(&self.file).unwrap()
    }
}

#[tokio::test]
async fn the_preview_says_what_the_import_then_does() {
    let cli = Cli::new(Some(HISTORY)).await;

    let preview = cli.history.import(false, NOW).await.unwrap();

    assert!(preview.found);
    // 101, 102, 103 and 105.
    assert_eq!((preview.shows, preview.added, preview.unchanged), (4, 4, 0));
    // 1 to 5, 1 to 4, 1 to 7 and 7.5.
    assert_eq!(preview.episodes, 17);
    let skipped: Vec<_> = preview
        .skipped
        .iter()
        .map(|line| (line.title.as_str(), line.reason))
        .collect();
    let expected = [
        ("From another source", SkipReason::LegacyId),
        ("No number", SkipReason::Episode),
        ("only two fields", SkipReason::Malformed),
    ];
    assert_eq!(skipped, expected);
    assert_eq!(cli.library.entry(101).await, None);

    let done = cli.history.import(true, NOW).await.unwrap();
    assert_eq!(done, preview);
    let first = cli.library.entry(101).await.unwrap();
    assert_eq!((first.status, first.progress), (LibraryStatus::Watching, 5));
    let title = "SELECT title_romaji FROM shows WHERE anilist_id = 101";
    assert_eq!(cli.library.text(title).await, "First show, renamed");
    let third = "SELECT title_romaji FROM shows WHERE anilist_id = 103";
    assert_eq!(cli.library.text(third).await, "Third show");

    let again = cli.history.import(true, NOW).await.unwrap();
    assert_eq!((again.added, again.updated, again.unchanged), (0, 0, 4));
    assert_eq!(again.episodes, 0);
}

#[tokio::test]
async fn later_lines_count_as_watched_later() {
    let cli = Cli::new(Some(HISTORY)).await;

    cli.history.import(true, NOW).await.unwrap();

    let order = "SELECT group_concat(anilist_id, ' ') FROM
                   (SELECT anilist_id FROM library_entries ORDER BY updated_at)";
    assert_eq!(cli.library.text(order).await, "102 103 101 105");
}

#[tokio::test]
async fn an_import_of_the_history_only_adds() {
    let cli = Cli::new(Some(b"2\tal:1\tOne\n3\tal:2\tTwo\n1\tal:3\tThree\n")).await;
    cli.library
        .run(
            "INSERT INTO library_entries (anilist_id, status, progress, created_at, updated_at)
               VALUES (1, 'completed', 12, 100, 200), (2, 'planning', 0, 100, 200);
             INSERT INTO watch_progress VALUES
               (1, '1', 1, 0, NULL, 1, 150, NULL, 150),
               (1, '2', 2, 0, NULL, 1, 150, NULL, 150),
               (3, '1', 1, 33, 1400, 0, NULL, 'sub', 150);",
        )
        .await;

    let done = cli.history.import(true, NOW).await.unwrap();

    assert_eq!((done.added, done.updated, done.unchanged), (1, 1, 1));
    let kept = cli.library.entry(1).await.unwrap();
    assert_eq!(
        (kept.status, kept.progress, kept.updated_at),
        (LibraryStatus::Completed, 12, 200)
    );
    let begun = cli.library.entry(2).await.unwrap();
    assert_eq!((begun.status, begun.progress), (LibraryStatus::Watching, 3));
    let export = cli.library.export().await;
    let first = &export.progress[0];
    assert_eq!(first.watched_at, Some(150));
    let third = export.progress.iter().find(|row| row.anilist_id == 3);
    assert_eq!(third.unwrap().position_s, 33.0);
}

#[tokio::test]
async fn a_missing_history_is_said_and_not_made() {
    let cli = Cli::new(None).await;

    let done = cli.history.import(true, NOW).await.unwrap();

    assert!(!done.found);
    assert_eq!(done.shows, 0);
    assert!(!cli.file.exists());
}

#[tokio::test]
async fn a_history_that_cannot_be_read_is_an_error() {
    let cli = Cli::new(None).await;
    std::fs::create_dir_all(&cli.file).unwrap();

    let failed = cli.history.import(false, NOW).await;

    assert!(matches!(
        failed,
        Err(StorageError::HistoryUnreadable { .. })
    ));
}

#[tokio::test]
async fn nothing_is_written_back_unless_it_is_asked_for() {
    let cli = Cli::new(Some(HISTORY)).await;
    cli.source_title(101, "First show").await;

    cli.watched(101, "6").await;

    assert_eq!(cli.content(), HISTORY);
}

#[tokio::test]
async fn a_mark_takes_the_place_of_the_shows_line_and_leaves_the_others() {
    // The other lines: an end of line of Windows, bytes that are no UTF-8, and no end at all.
    let cli = Cli::new(Some(
        b"3\tal:101\tOld\n9\tal:1010\tNear\r\n2\tal:101:old\tOlder\n1\t\xff\tNot text",
    ))
    .await;
    cli.write_back().await;
    cli.source_title(101, "First\tshow (12 episodes)").await;

    cli.watched(101, "6").await;

    let expected: &[u8] =
        b"9\tal:1010\tNear\r\n1\t\xff\tNot text\n6\tal:101\tFirst show (12 episodes)\n";
    assert_eq!(cli.content(), expected);
}

#[tokio::test]
async fn a_mark_made_by_hand_never_takes_the_shows_line_back() {
    let line = |episode: &str| format!("{episode}\tal:101\tFirst show\n");
    // In the file, marked by hand, and in the file afterwards.
    for (there, marked, after) in [
        ("10", "4", "10"),
        ("10", "10", "10"),
        ("10", "11", "11"),
        ("7.5", "7", "7.5"),
        ("7", "7.5", "7.5"),
    ] {
        let cli = Cli::new(Some(line(there).as_bytes())).await;
        cli.write_back().await;
        cli.source_title(101, "First show").await;

        let episode = EpisodeNumber(marked.into());
        cli.history.marked_by_hand(AnilistId(101), &[episode]).await;

        assert_eq!(cli.content(), line(after).as_bytes(), "{there}, {marked}");
    }

    // What is played goes into the file as it is, as ani-cli writes it.
    let cli = Cli::new(Some(line("10").as_bytes())).await;
    cli.write_back().await;
    cli.source_title(101, "First show").await;
    cli.watched(101, "4").await;
    assert_eq!(cli.content(), line("4").as_bytes());
}

#[tokio::test]
async fn the_history_is_made_and_a_link_stays_a_link() {
    let cli = Cli::new(None).await;
    cli.write_back().await;
    cli.source_title(101, "First show").await;

    cli.watched(101, "1").await;

    assert_eq!(cli.content(), b"1\tal:101\tFirst show\n");

    #[cfg(unix)]
    {
        let target = cli.library.folder.path().join("real-history");
        std::fs::rename(&cli.file, &target).unwrap();
        std::os::unix::fs::symlink(&target, &cli.file).unwrap();

        cli.watched(101, "2").await;

        assert!(cli.file.symlink_metadata().unwrap().is_symlink());
        assert_eq!(std::fs::read(&target).unwrap(), b"2\tal:101\tFirst show\n");
    }
}

#[tokio::test]
async fn a_show_without_a_title_is_not_written() {
    let cli = Cli::new(Some(HISTORY)).await;
    cli.write_back().await;

    cli.watched(999, "1").await;

    assert_eq!(cli.content(), HISTORY);
}

#[test]
fn the_history_is_where_ani_cli_looks_for_it() {
    let home = Path::new("/home/someone");
    let cases: [(&[(&str, &str)], &str); 5] = [
        (&[], "/home/someone/.local/state/ani-cli/ani-hsts"),
        (&[("XDG_STATE_HOME", "/state")], "/state/ani-cli/ani-hsts"),
        (
            &[("XDG_STATE_HOME", "")],
            "/home/someone/.local/state/ani-cli/ani-hsts",
        ),
        (
            &[("ANI_CLI_HIST_DIR", "/own"), ("XDG_STATE_HOME", "/state")],
            "/own/ani-hsts",
        ),
        (
            &[("ANI_CLI_HIST_DIR", "relative")],
            "/home/someone/.local/state/ani-cli/ani-hsts",
        ),
    ];
    for (variables, expected) in cases {
        let var = |name: &str| {
            let found = variables.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| value.into())
        };
        // A path of Unix is not absolute on Windows.
        if cfg!(unix) {
            assert_eq!(
                history_file(var, home),
                Path::new(expected),
                "{variables:?}"
            );
        }
    }
}
