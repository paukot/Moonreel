// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_common::paths::AppPaths;
use moonreel_storage::settings::SettingsDefaults;
use moonreel_storage::{LibraryEntry, LibraryPatch, LibraryStatus};
use serde_json::json;
use tauri::async_runtime::block_on;
use tempfile::TempDir;

use super::{LibraryFilter, RemoveOptions};
use crate::folders::Folders;
use crate::logging::Logging;
use crate::overrides::Overrides;
use crate::state::AppState;

const SHOW: AnilistId = AnilistId(7);

fn open(folder: &Path) -> AppState {
    let defaults = SettingsDefaults {
        downloads_folder: "/videos/Moonreel".into(),
        pre_release: true,
    };
    let database = folder.join("moonreel.db");
    let logging = Logging::start(folder, None);
    let mut state = block_on(AppState::open(&database, defaults, "1.2.3".into(), logging));
    // The lists are the catalog's to name. A test asks nobody.
    state.start_catalog(folder.join("images"), &Overrides::default());
    state.catalog().unwrap().set_http(None);
    // Never the history of the one who runs the tests.
    state.start_history(folder.join("ani-hsts"));
    state
}

/// Moonreel's folders below `root`.
fn folders(root: &Path) -> Folders {
    let data = root.join("data");
    Folders {
        paths: AppPaths::new(
            data.clone(),
            root.join("cache"),
            data.join("logs"),
            root.join("videos"),
        ),
        home: None,
        identifier: "dev.moonreel.client".into(),
    }
}

fn episodes(numbers: &[&str]) -> Vec<EpisodeNumber> {
    numbers.iter().map(|&n| EpisodeNumber(n.into())).collect()
}

fn entry(state: &AppState) -> Option<LibraryEntry> {
    block_on(state.database().unwrap().library_entry(SHOW)).unwrap()
}

fn watched(state: &AppState) -> Vec<String> {
    let progress = block_on(state.database().unwrap().show_progress(SHOW)).unwrap();
    let mut marked: Vec<_> = progress
        .into_iter()
        .filter(|(_, row)| row.watched)
        .map(|(episode, _)| episode.0)
        .collect();
    marked.sort();
    marked
}

#[test]
fn many_episodes_are_marked_in_one_call_and_bring_the_watchlist_along() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let first = episodes(&["1", "2", "3"]);

    assert!(block_on(super::set_watched(&state, SHOW, &first, true)).unwrap());
    let added = entry(&state).unwrap();
    assert_eq!((added.status, added.progress), (LibraryStatus::Watching, 3));
    // Nothing to tell the page a second time.
    assert!(!block_on(super::set_watched(&state, SHOW, &first, true)).unwrap());

    let last = episodes(&["3"]);
    assert!(block_on(super::set_watched(&state, SHOW, &last, false)).unwrap());
    assert_eq!(entry(&state).unwrap().progress, 2);
    assert_eq!(watched(&state), ["1", "2"]);
}

#[test]
fn a_status_is_set_and_taken_away_with_or_without_the_progress() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let status = |status| {
        let patch = LibraryPatch {
            status: Some(status),
            ..LibraryPatch::default()
        };
        block_on(super::set_entry(&state, SHOW, &patch))
    };
    let remove = |forget_progress| {
        let options = RemoveOptions {
            forget_progress,
            also_on_trackers: false,
        };
        block_on(super::remove(&state, SHOW, options)).unwrap();
    };
    block_on(super::set_watched(&state, SHOW, &episodes(&["1"]), true)).unwrap();

    status(LibraryStatus::Dropped).unwrap();
    assert_eq!(entry(&state).unwrap().status, LibraryStatus::Dropped);

    remove(false);
    assert_eq!(entry(&state), None);
    assert_eq!(watched(&state), ["1"]);

    status(LibraryStatus::Planning).unwrap();
    remove(true);
    assert_eq!(entry(&state), None);
    assert!(watched(&state).is_empty());
}

/// The patch as the page writes it: a field left out stays, and null takes its value away.
fn patch(json: serde_json::Value) -> LibraryPatch {
    serde_json::from_value(json).unwrap()
}

#[test]
fn an_entry_is_changed_field_by_field_and_listed_with_it() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let change = |json| block_on(super::set_entry(&state, SHOW, &patch(json)));

    assert!(change(json!({"status": "paused"})).unwrap());
    assert!(change(json!({"score": 85, "started_on": "2026-03-04"})).unwrap());
    // Nothing of this is new, so the page has nothing to be told.
    assert!(!change(json!({"score": 85})).unwrap());
    assert!(change(json!({"score": null})).unwrap());
    let kept = entry(&state).unwrap();
    assert_eq!(kept.score, None);
    assert_eq!(kept.started_on.as_deref(), Some("2026-03-04"));
    assert_eq!(kept.status, LibraryStatus::Paused);

    let refused = change(json!({"finished_on": "tomorrow"})).unwrap_err();
    assert_eq!(refused.code, "app.internal");

    let filter = LibraryFilter {
        status: LibraryStatus::Paused,
    };
    let list = block_on(super::list(&state, filter)).unwrap();
    assert_eq!(list.counts.paused, 1);
    assert_eq!(
        list.entries[0].entry.started_on.as_deref(),
        Some("2026-03-04")
    );
}

#[test]
fn a_mark_set_by_hand_reaches_the_history_of_ani_cli() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let settings = state.settings_store().unwrap();
    block_on(settings.set("library.anicli_writeback", &json!(true))).unwrap();
    let file = folder.path().join("ani-hsts");
    std::fs::write(&file, "1\tal:7\tPaper Harbour\n").unwrap();
    // The show has no source and no name from AniList but the title of an import.
    let history = state.anicli_history().unwrap();
    block_on(history.import(true, 2_000_000_000)).unwrap();

    let next = episodes(&["2", "3"]);
    assert!(block_on(super::set_watched(&state, SHOW, &next, true)).unwrap());
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "3\tal:7\tPaper Harbour\n"
    );

    // A mark that is taken away leaves the history as it is.
    block_on(super::set_watched(&state, SHOW, &next, false)).unwrap();
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "3\tal:7\tPaper Harbour\n"
    );
}

#[test]
fn a_mark_set_by_hand_never_takes_the_history_of_ani_cli_back() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let settings = state.settings_store().unwrap();
    block_on(settings.set("library.anicli_writeback", &json!(true))).unwrap();
    let file = folder.path().join("ani-hsts");
    std::fs::write(&file, "10\tal:7\tPaper Harbour\n").unwrap();
    let history = state.anicli_history().unwrap();
    block_on(history.import(true, 2_000_000_000)).unwrap();
    block_on(super::set_watched(&state, SHOW, &episodes(&["4"]), false)).unwrap();

    // Episode 4 was left out, and is marked afterwards.
    assert!(block_on(super::set_watched(&state, SHOW, &episodes(&["4"]), true)).unwrap());

    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "10\tal:7\tPaper Harbour\n"
    );
}

#[test]
fn a_library_written_to_a_file_is_read_into_another_one() {
    let folder = TempDir::new().unwrap();
    let from = open(folder.path());
    block_on(super::set_watched(&from, SHOW, &episodes(&["1"]), true)).unwrap();
    let file = folder.path().join("library.json");

    let own = folders(folder.path());
    let inside = own.paths.data().join("library.json");
    let refused = block_on(super::export(&from, &own, inside.clone())).unwrap_err();
    assert_eq!(refused.code, "app.export_in_own_folder");
    assert!(!inside.exists());

    let written = block_on(super::export(&from, &own, file.clone())).unwrap();
    assert_eq!((written.shows, written.history), (1, 0));
    assert_eq!(written.file, file.display().to_string());

    let other = TempDir::new().unwrap();
    let into = open(other.path());
    let summary = block_on(super::import(&into, file)).unwrap();
    assert_eq!((summary.added, summary.episodes), (1, 1));
    assert_eq!(entry(&into).unwrap().progress, 1);

    let gone = folder.path().join("nothing.json");
    let refused = block_on(super::import(&into, gone)).unwrap_err();
    assert_eq!(refused.code, "library.import_unreadable");
}
