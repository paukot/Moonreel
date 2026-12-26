// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_common::time::unix_now;
use moonreel_storage::HistoryEvent;
use moonreel_storage::settings::SettingsDefaults;
use serde_json::json;
use tauri::async_runtime::block_on;
use tempfile::TempDir;

use super::{ClearScope, HistoryRange};
use crate::logging::Logging;
use crate::overrides::Overrides;
use crate::state::AppState;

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
    state
}

fn recent(state: &AppState) -> Vec<String> {
    block_on(super::recent_searches(state)).unwrap()
}

#[test]
fn searches_are_kept_newest_first_until_they_are_removed() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let remember = |query| block_on(super::remember_search(&state, query));
    remember("tou");
    remember(" lantern ");
    remember("  ");
    assert_eq!(recent(&state), ["lantern", "tou"]);

    block_on(super::forget_search(&state, "lantern")).unwrap();
    assert_eq!(recent(&state), ["tou"]);

    block_on(super::clear(&state, ClearScope::Searches)).unwrap();
    assert!(recent(&state).is_empty());
}

#[test]
fn nothing_is_kept_when_remembering_is_off() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let off = json!(false);
    let settings = state.settings_store().unwrap();
    block_on(settings.set("search.remember", &off)).unwrap();

    block_on(super::remember_search(&state, "tou"));

    assert!(recent(&state).is_empty());
}

#[test]
fn a_show_taken_out_of_continue_watching_is_not_listed() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let database = state.database().unwrap();
    let show = AnilistId(7);
    let watched = [EpisodeNumber("1".into())];
    block_on(crate::commands::library::set_watched(
        &state, show, &watched, true,
    ))
    .unwrap();
    let listed = || block_on(database.continue_watching(180, unix_now())).unwrap();
    assert_eq!(listed().len(), 1);

    block_on(super::hide_continue(&state, show)).unwrap();

    assert!(listed().is_empty());
}

fn sit(state: &AppState, started_at: i64) {
    let event = HistoryEvent {
        anilist_id: AnilistId(7),
        episode: EpisodeNumber("1".into()),
        started_at,
        ended_at: started_at + 60,
        seconds_watched: 60.0,
        backend: "mpv".into(),
        was_local: false,
        mode: None,
    };
    block_on(state.database().unwrap().add_history_event(&event)).unwrap();
}

#[test]
fn the_history_is_listed_in_pages_and_loses_single_rows_or_all_of_them() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    for at in [100, 200, 300] {
        sit(&state, at);
    }
    let page = |limit| {
        let range = HistoryRange {
            before: None,
            limit,
        };
        block_on(super::list(&state, range)).unwrap()
    };

    let first = page(2);
    assert_eq!(first.items.len(), 2);
    assert!(first.next.is_some());
    // A page holds a row at least.
    assert_eq!(page(0).items.len(), 1);

    let id = first.items[0].id;
    assert_eq!(
        block_on(super::remove(&state, id)).unwrap(),
        Some(AnilistId(7))
    );
    assert_eq!(block_on(super::remove(&state, id)).unwrap(), None);
    assert_eq!(page(10).items.len(), 2);

    block_on(super::clear(&state, ClearScope::Events)).unwrap();
    assert!(page(10).items.is_empty());
}
