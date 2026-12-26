// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_common::ids::{
    AnilistId, EpisodeNumber, LocalId, Mode, SourceRef, SourceRefKind, SourceShow,
};
use moonreel_engine::WantedShow;
use moonreel_storage::Position;
use moonreel_storage::settings::SettingsDefaults;
use serde_json::json;
use tauri::async_runtime::block_on;
use tempfile::TempDir;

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
    let shown = block_on(super::show(state, wanted)).unwrap();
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
    block_on(database.mark_watched(SHOW, &episode("1"), Mode::Sub, 10)).unwrap();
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

    let shown = block_on(super::show(&state, WantedShow::Local(LocalId(99))));

    assert_eq!(shown.unwrap_err().code, "engine.result_shifted");
}
