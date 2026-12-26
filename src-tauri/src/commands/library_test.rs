// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_storage::settings::SettingsDefaults;
use moonreel_storage::{LibraryEntry, LibraryStatus};
use tauri::async_runtime::block_on;
use tempfile::TempDir;

use super::{LibraryPatch, RemoveOptions};
use crate::logging::Logging;
use crate::state::AppState;

const SHOW: AnilistId = AnilistId(7);

fn open(folder: &Path) -> AppState {
    let defaults = SettingsDefaults {
        downloads_folder: "/videos/Moonreel".into(),
        pre_release: true,
    };
    let database = folder.join("moonreel.db");
    let logging = Logging::start(folder, None);
    block_on(AppState::open(&database, defaults, "1.2.3".into(), logging))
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
    let status = |status| block_on(super::set_entry(&state, SHOW, LibraryPatch { status }));
    let remove = |forget_progress| {
        let options = RemoveOptions { forget_progress };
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
