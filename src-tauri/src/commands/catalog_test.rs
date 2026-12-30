// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_catalog::RowId;
use moonreel_common::ids::{
    AnilistId, EpisodeNumber, LocalId, Mode, SourceRef, SourceRefKind, SourceShow, WantedShow,
};
use moonreel_storage::settings::SettingsDefaults;
use moonreel_storage::{Guess, LibraryRules, Position, ShowData, StoredSource};
use serde_json::json;
use tauri::async_runtime::block_on;
use tempfile::TempDir;

use crate::logging::Logging;
use crate::overrides::Overrides;
use crate::state::AppState;

const SHOW: AnilistId = AnilistId(7);

fn open(folder: &Path) -> AppState {
    let defaults = SettingsDefaults { pre_release: true };
    let database = folder.join("moonreel.db");
    let logging = Logging::start(folder, None);
    let mut state = block_on(AppState::open(&database, defaults, "1.2.3".into(), logging));
    state.start_catalog(folder.join("images"), &Overrides::default());
    // A test asks nobody.
    state.catalog().unwrap().set_http(None);
    state
}

fn found(title: &str) -> SourceShow {
    SourceShow {
        source_ref: SourceRef {
            provider: "test".into(),
            kind: SourceRefKind::Bridge {
                token: "token".into(),
            },
        },
        title: title.into(),
        anilist_id: Some(SHOW),
        local_id: None,
        mal_id: None,
    }
}

fn answer(state: &AppState, wanted: WantedShow) -> serde_json::Value {
    let shown = block_on(super::show(state, wanted, false)).unwrap();
    serde_json::to_value(shown).unwrap()
}

#[test]
fn a_show_comes_with_where_each_episode_goes_on() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let database = state.database().unwrap();
    block_on(database.remember_shows(&[found("Lantern")], 1)).unwrap();
    let position = |seconds| Position {
        seconds,
        duration: Some(1000.0),
        mode: Mode::Sub,
    };
    let episode = |number: &str| EpisodeNumber(number.into());
    // Past the threshold, so there is nothing to resume.
    block_on(database.put_position(SHOW, &episode("1"), position(990.0), 10)).unwrap();
    let rules = LibraryRules::from(&*state.settings());
    block_on(database.mark_watched(SHOW, &episode("1"), Mode::Sub, rules, 10)).unwrap();
    block_on(database.put_position(SHOW, &episode("2"), position(400.0), 20)).unwrap();

    let shown = answer(&state, WantedShow::Anilist(SHOW));

    assert_eq!(shown["title"], "Lantern");
    assert_eq!(
        shown["source_ref"]["kind"],
        json!({ "type": "bridge", "token": "token" })
    );
    assert_eq!(
        shown["episodes"],
        json!([
            { "episode": "2", "position": 400.0, "duration": 1000.0, "watched": false, "resume_at": 400.0 },
            { "episode": "1", "position": 990.0, "duration": 1000.0, "watched": true, "resume_at": null },
        ])
    );
}

#[test]
fn a_show_nobody_has_searched_for_is_empty() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());

    let shown = answer(&state, WantedShow::Anilist(SHOW));

    assert_eq!(shown["title"], "");
    assert_eq!(shown["source_ref"], json!(null));
    assert_eq!(shown["episodes"], json!([]));
    assert_eq!(shown["moves_along"], false);
}

#[test]
fn a_show_says_whether_what_was_watched_would_go_along_to_another_entry() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let database = state.database().unwrap();
    // A result that carries no ID: nothing has confirmed this one.
    let unconfirmed = SourceShow {
        anilist_id: None,
        ..found("Lantern")
    };
    let chosen = StoredSource::chosen(SHOW, &unconfirmed, 10);
    block_on(database.choose_source(SHOW, &chosen)).unwrap();
    let watch = |episode: &str, at| {
        let position = Position {
            seconds: 400.0,
            duration: Some(1000.0),
            mode: Mode::Sub,
        };
        block_on(database.put_position(SHOW, &EpisodeNumber(episode.into()), position, at))
            .unwrap();
    };
    let moves = || answer(&state, WantedShow::Anilist(SHOW))["moves_along"].clone();

    watch("1", 20);
    assert_eq!(moves(), true);

    // Recorded before the address was there: it was meant for this very show.
    watch("2", 5);
    assert_eq!(moves(), false);
}

#[test]
fn a_lone_unmatched_result_is_called_what_was_searched_for() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let address = SourceRef {
        provider: "test".into(),
        kind: SourceRefKind::Fallback {
            query: "lantern".into(),
            index: 1,
            title: String::new(),
        },
    };
    let ids = block_on(state.database().unwrap().remember_unmatched(&[address], 1)).unwrap();

    let shown = answer(&state, WantedShow::Local(ids[0]));

    assert_eq!(shown["title"], "lantern");
    assert_eq!(shown["local_id"], json!(ids[0].0));
}

#[test]
fn a_local_id_that_is_gone_says_that_the_results_moved() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());

    let shown = block_on(super::show(&state, WantedShow::Local(LocalId(99)), false));

    assert_eq!(shown.unwrap_err().code, "catalog.not_found");
}

#[test]
fn what_anilist_said_is_shown_in_the_chosen_language_and_stays_when_it_cannot_be_asked() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let database = state.database().unwrap();
    block_on(database.remember_shows(&[found("Source name")], 1)).unwrap();
    let before = answer(&state, WantedShow::Anilist(SHOW));
    assert_eq!(before["info"], json!(null));
    assert_eq!(before["stale"], true);
    let show = ShowData {
        anilist_id: SHOW,
        mal_id: None,
        title_romaji: Some("Tou no Hi".into()),
        title_english: Some("Lighthouse".into()),
        title_native: None,
        synonyms: Vec::new(),
        format: None,
        status: Some("RELEASING".into()),
        episodes_total: None,
        duration_min: None,
        season: None,
        season_year: None,
        start_date: None,
        end_date: None,
        genres: Vec::new(),
        score: None,
        synopsis: None,
        cover_url: None,
        cover_url_extra_large: Some("https://s4.anilist.co/poster.jpg".into()),
        cover_color: None,
        banner_url: None,
        next_airing_episode: None,
        next_airing_at: None,
        relations: Vec::new(),
        extra: Default::default(),
    };
    // Long ago, so that asking again is due.
    block_on(database.put_show(&show, 100)).unwrap();

    let shown = answer(&state, WantedShow::Anilist(SHOW));

    assert_eq!(shown["title"], "Lighthouse");
    assert_eq!(shown["info"]["poster"], true);
    assert_eq!(shown["info"]["title_romaji"], "Tou no Hi");
    // Addresses of pictures stay in the host.
    assert_eq!(shown["info"].get("cover_url_extra_large"), None);
    assert_eq!(
        (&shown["fetched_at"], &shown["stale"]),
        (&json!(100), &json!(true))
    );

    let romaji = json!("romaji");
    block_on(
        state
            .settings_store()
            .unwrap()
            .set("ui.title_language", &romaji),
    )
    .unwrap();
    assert_eq!(
        answer(&state, WantedShow::Anilist(SHOW))["title"],
        "Tou no Hi"
    );

    let refused = block_on(super::show(&state, WantedShow::Anilist(SHOW), true));
    assert_eq!(refused.unwrap_err().code, "catalog.network");
    assert_eq!(
        answer(&state, WantedShow::Anilist(SHOW))["info"]["poster"],
        true
    );
}

#[test]
fn a_show_comes_with_its_list_and_with_whether_its_entry_was_a_guess() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let database = state.database().unwrap();
    let before = answer(&state, WantedShow::Anilist(SHOW));
    assert_eq!(
        (&before["library"], &before["needs_check"]),
        (&json!(null), &json!(false))
    );

    let guess = Guess {
        confidence: 0.8,
        needs_check: true,
    };
    let mut result = found("Lantern");
    result.anilist_id = None;
    block_on(database.remember_guess(SHOW, &result, guess, 1)).unwrap();
    let rules = LibraryRules::from(&*state.settings());
    let first = [EpisodeNumber("1".into())];
    block_on(database.set_watched(SHOW, &first, true, rules, 10)).unwrap();

    let shown = answer(&state, WantedShow::Anilist(SHOW));

    let state = &shown["library"];
    assert_eq!(
        (&state["status"], &state["progress"]),
        (&json!("watching"), &json!(1))
    );
    assert_eq!(shown["needs_check"], true);
}

#[test]
fn home_lists_what_is_on_this_computer_without_anilist() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());
    let database = state.database().unwrap();
    block_on(database.remember_shows(&[found("Lantern")], 1)).unwrap();
    let position = Position {
        seconds: 400.0,
        duration: Some(1000.0),
        mode: Mode::Sub,
    };
    let now = moonreel_common::time::unix_now();
    let episode = EpisodeNumber("2".into());
    block_on(database.put_position(SHOW, &episode, position, now)).unwrap();

    let rows = block_on(super::rows(&state, &[RowId::Continue], false, false)).unwrap();

    assert_eq!(
        serde_json::to_value(rows).unwrap(),
        json!([{
            "id": "continue",
            "shows": [{
                "show": { "anilist_id": 7, "title": "Lantern", "info": null },
                "availability": null,
                "status": null,
                "next": {
                    "episode": "2",
                    "file_id": null,
                    "position": 400.0,
                    "duration": 1000.0,
                    "mode": "sub",
                    "new": false,
                },
                "airing": null,
            }],
            "fetched_at": null,
            "stale": false,
        }])
    );
}

#[test]
fn a_row_that_cannot_be_fetched_leaves_what_is_known_of_the_others() {
    let folder = TempDir::new().unwrap();
    let state = open(folder.path());

    let ids = [RowId::Continue, RowId::Season];
    let asked = block_on(super::rows(&state, &ids, true, false));
    let known = block_on(super::rows(&state, &ids, false, false));

    assert_eq!(asked.unwrap_err().code, "catalog.network");
    assert_eq!(known.unwrap().len(), 2);
}
