// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_common::paths::AppPaths;
use moonreel_storage::settings::SettingsDefaults;
use moonreel_storage::{
    EntryDetails, LibraryEntry, LibraryPatch, LibraryStatus, OutboxAction, TrackerAccount,
    TrackerAccountStatus, TrackerKind, TrackerLink,
};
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
    let defaults = SettingsDefaults { pre_release: true };
    let database = folder.join("moonreel.db");
    let logging = Logging::start(folder, None);
    let mut state = block_on(AppState::open(&database, defaults, "1.2.3".into(), logging));
    // The lists are the catalog's to name. A test asks nobody.
    state.start_catalog(folder.join("images"), &Overrides::default());
    state.catalog().unwrap().set_http(None);
    state
}

/// Moonreel's folders below `root`.
fn folders(root: &Path) -> Folders {
    let data = root.join("data");
    Folders {
        paths: AppPaths::new(data.clone(), root.join("cache"), data.join("logs")),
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

    assert!(
        block_on(super::set_watched(&state, SHOW, &first, true))
            .unwrap()
            .changed
    );
    let added = entry(&state).unwrap();
    assert_eq!((added.status, added.progress), (LibraryStatus::Watching, 3));
    // Nothing to tell the page a second time.
    assert!(
        !block_on(super::set_watched(&state, SHOW, &first, true))
            .unwrap()
            .changed
    );

    let last = episodes(&["3"]);
    assert!(
        block_on(super::set_watched(&state, SHOW, &last, false))
            .unwrap()
            .changed
    );
    assert_eq!(entry(&state).unwrap().progress, 2);
    assert_eq!(watched(&state), ["1", "2"]);
}

#[test]
fn many_shows_change_their_list_together_and_leave_it_together() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let shows = [SHOW, AnilistId(8), AnilistId(9)];
    let patch = LibraryPatch {
        status: Some(LibraryStatus::Paused),
        ..LibraryPatch::default()
    };
    let paused = || {
        let filter = LibraryFilter::Status(LibraryStatus::Paused);
        block_on(super::list(&state, filter)).unwrap().counts.paused
    };

    block_on(super::set_entries(&state, &shows, &patch)).unwrap();
    assert_eq!(paused(), 3);

    block_on(super::remove_many(&state, &shows[1..])).unwrap();
    assert_eq!(paused(), 1);
    assert!(entry(&state).is_some());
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

/// The shows that wait for AniList.
fn queued(state: &AppState) -> Vec<(u32, OutboxAction)> {
    let rows = block_on(state.database().unwrap().outbox(TrackerKind::Anilist)).unwrap();
    rows.into_iter()
        .map(|row| (row.anilist_id.0, row.action))
        .collect()
}

#[test]
fn every_change_of_the_library_is_queued_for_a_connected_tracker() {
    let folder = TempDir::new().unwrap();
    let mut state = open(folder.path());
    let events = state.start_trackers(folder.path().join("tokens.json"));
    assert!(events.is_some());
    let planned = LibraryPatch {
        status: Some(LibraryStatus::Planning),
        ..LibraryPatch::default()
    };
    // Nobody is signed in.
    block_on(super::set_entry(&state, SHOW, &planned)).unwrap();
    assert_eq!(queued(&state), []);
    let account = TrackerAccount {
        tracker: TrackerKind::Anilist,
        username: "tester".into(),
        user_id: "42".into(),
        client_id: None,
        status: TrackerAccountStatus::Connected,
        last_synced_at: Some(1),
        created_at: 1,
        signed_in_until: None,
        score_format: None,
        avatar_url: None,
        title_language: None,
        unread: 0,
    };
    let database = state.database().unwrap();
    block_on(database.tracker_account_upsert(&account)).unwrap();

    let push = OutboxAction::Push;
    block_on(super::set_watched(&state, SHOW, &episodes(&["1"]), true)).unwrap();
    block_on(super::set_entries(&state, &[AnilistId(8)], &planned)).unwrap();
    assert_eq!(queued(&state), [(7, push), (8, push)]);
    let options = RemoveOptions {
        forget_progress: false,
        also_on_trackers: true,
    };
    block_on(super::remove(&state, SHOW, options)).unwrap();
    assert_eq!(queued(&state), [(7, OutboxAction::Delete), (8, push)]);

    let error = "tracker.rejected";
    let row = block_on(database.outbox_row(TrackerKind::Anilist, AnilistId(8)));
    let version = row.unwrap().unwrap().version;
    let given_up = database.outbox_failed(TrackerKind::Anilist, AnilistId(8), version, error, None);
    block_on(given_up).unwrap();
    let queues = block_on(crate::commands::trackers::queue(&state)).unwrap();
    assert_eq!((queues.len(), queues[0].waiting), (1, 1));
    let failed = &queues[0].failed;
    assert_eq!((failed.len(), failed[0].show.anilist_id.0), (1, 8));
    assert_eq!(
        (failed[0].error.as_str(), failed[0].retry_at),
        (error, None)
    );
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

    let filter = LibraryFilter::Status(LibraryStatus::Paused);
    let list = block_on(super::list(&state, filter)).unwrap();
    assert_eq!(list.counts.paused, 1);
    assert_eq!(
        list.entries[0].entry.started_on.as_deref(),
        Some("2026-03-04")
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

#[test]
fn an_entry_is_read_for_the_editor_and_its_collection_listed_and_deleted() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let edited = || block_on(super::edited(&state, SHOW)).unwrap();
    assert_eq!((edited().show.anilist_id, edited().entry), (SHOW, None));

    let change = patch(json!({
        "status": "watching", "private": true, "priority": 2, "tags": ["b", "a"],
        "collections": ["Rainy days"],
    }));
    block_on(super::set_entry(&state, SHOW, &change)).unwrap();
    let details = EntryDetails {
        advanced_scores: Some([("Story".to_owned(), 85.0)].into()),
        ..EntryDetails::default()
    };
    let link = TrackerLink {
        tracker: TrackerKind::Anilist,
        anilist_id: SHOW,
        remote_media_id: "7".into(),
        remote_entry_id: None,
        remote_status: "CURRENT".into(),
        remote_progress: 0,
        remote_score: None,
        remote_details: Some(details),
        synced_local_updated_at: 1,
        local_removed: false,
    };
    block_on(state.database().unwrap().tracker_link_upsert(&link)).unwrap();

    let shown = edited();
    let entry = shown.entry.unwrap();
    assert_eq!((entry.private, entry.priority), (true, 2));
    assert_eq!(entry.tags, ["a", "b"]);
    assert_eq!(entry.collections, ["Rainy days"]);
    assert_eq!(shown.advanced_scores["Story"], 85.0);

    let filter = || LibraryFilter::Collection("Rainy days".into());
    let listed = || block_on(super::list(&state, filter())).unwrap();
    assert_eq!(listed().entries.len(), 1);
    // Without a tracker it is only here.
    block_on(super::delete_collection(&state, "Rainy days")).unwrap();
    assert_eq!(listed().entries.len(), 0);
    assert!(edited().entry.is_some());
}

#[test]
fn watching_a_show_again_from_its_start_forgets_the_marks() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    block_on(super::set_watched(
        &state,
        SHOW,
        &episodes(&["1", "2"]),
        true,
    ))
    .unwrap();
    let again = patch(json!({"status": "rewatching"}));
    assert!(block_on(super::set_entry(&state, SHOW, &again)).unwrap());
    assert_eq!(entry(&state).unwrap().progress, 0);
    assert_eq!(watched(&state), [""; 0]);
}
