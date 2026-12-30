// SPDX-License-Identifier: GPL-3.0-or-later

// clippy.toml reaches only `#[test]` functions, not the helpers beside them.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use moonreel_common::error::CommandError;
use moonreel_storage::Database;
use moonreel_storage::settings::{
    InternalSettings, LogLevel, Page, Settings, SettingsDefaults, SettingsStore, Theme,
    UpdateChannel,
};
use serde_json::{Value, json};
use sqlx::ConnectOptions;
use sqlx::sqlite::SqliteConnectOptions;
use tempfile::TempDir;

const AN_ABSOLUTE_PATH: &str = "/videos/Moonreel";

fn defaults() -> SettingsDefaults {
    SettingsDefaults { pre_release: false }
}

struct Fixture {
    _folder: TempDir,
    file: PathBuf,
    store: SettingsStore,
}

impl Fixture {
    async fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let file = folder.path().join("moonreel.db");
        let store = Self::open(&file).await;
        Self {
            _folder: folder,
            file,
            store,
        }
    }

    async fn open(file: &std::path::Path) -> SettingsStore {
        let database = Database::open(file).await.unwrap();
        SettingsStore::load(database, defaults()).await.unwrap()
    }

    async fn rows(&self) -> Vec<(String, String)> {
        let mut connection = SqliteConnectOptions::new()
            .filename(&self.file)
            .connect()
            .await
            .unwrap();
        sqlx::query_as("SELECT key, value FROM settings ORDER BY key")
            .fetch_all(&mut connection)
            .await
            .unwrap()
    }

    async fn insert(&self, key: &str, value: &str) {
        let mut connection = SqliteConnectOptions::new()
            .filename(&self.file)
            .connect()
            .await
            .unwrap();
        sqlx::query("INSERT INTO settings VALUES (?, ?)")
            .bind(key)
            .bind(value)
            .execute(&mut connection)
            .await
            .unwrap();
    }
}

fn keys(value: &impl serde::Serialize) -> BTreeSet<String> {
    let Value::Object(map) = serde_json::to_value(value).unwrap() else {
        panic!("not an object");
    };
    map.into_iter().map(|(key, _)| key).collect()
}

/// The keys and the raw default cell of every table in docs/09-settings.md.
fn documented() -> (Vec<(String, String)>, BTreeSet<String>) {
    let document = include_str!("../../../docs/09-settings.md");
    let (pages, rest) = document.split_once("## Internal keys").unwrap();
    let (internal, _) = rest.split_once("\n## ").unwrap();

    let rows = |text: &str| -> Vec<Vec<String>> {
        text.lines()
            .filter(|line| line.starts_with("| `"))
            .map(|line| line.split('|').map(|cell| cell.trim().into()).collect())
            .collect()
    };
    let settings = rows(pages)
        .into_iter()
        .map(|cells| (cells[1].trim_matches('`').into(), cells[3].clone()))
        .collect();
    let internal = rows(internal)
        .into_iter()
        .flat_map(|cells| {
            let names = cells[1].split('`').skip(1).step_by(2);
            names.map(String::from).collect::<Vec<_>>()
        })
        .collect();
    (settings, internal)
}

#[test]
fn the_registry_has_every_documented_key_and_no_other() {
    let (settings, internal) = documented();
    let settings: BTreeSet<String> = settings.into_iter().map(|(key, _)| key).collect();

    assert_eq!(keys(&Settings::defaults(&defaults())), settings);
    assert_eq!(keys(&InternalSettings::defaults(&defaults())), internal);
}

#[test]
fn the_defaults_are_the_documented_ones() {
    let actual = serde_json::to_value(Settings::defaults(&defaults())).unwrap();
    let mut compared = 0;
    for (key, cell) in documented().0 {
        let expected = match cell.as_str() {
            "empty" => json!(""),
            // `stable` (`beta` in pre-1.0 builds)
            text if text.starts_with('`') => {
                let text = text.split('`').nth(1).unwrap();
                serde_json::from_str(text).unwrap_or_else(|_| json!(text))
            }
            text => serde_json::from_str(text).unwrap(),
        };
        if let (Some(actual), Some(expected)) = (actual[&key].as_f64(), expected.as_f64()) {
            assert!((actual - expected).abs() < f64::EPSILON, "{key}");
        } else {
            assert_eq!(actual[&key], expected, "{key}");
        }
        compared += 1;
    }
    assert!(compared > 60, "only {compared} defaults were compared");
}

#[test]
fn a_version_before_one_follows_the_beta_channel() {
    let defaults = SettingsDefaults { pre_release: true };
    assert_eq!(
        Settings::defaults(&defaults).updates_channel,
        UpdateChannel::Beta
    );
}

#[tokio::test]
async fn every_default_is_a_valid_value() {
    let fixture = Fixture::new().await;
    let settings = serde_json::to_value(Settings::defaults(&defaults())).unwrap();
    let internal = serde_json::to_value(InternalSettings::defaults(&defaults())).unwrap();
    for map in [settings, internal] {
        for (key, value) in map.as_object().unwrap() {
            fixture.store.set(key, value).await.expect(key);
        }
    }
}

#[tokio::test]
async fn a_change_is_seen_at_once_and_after_opening_again() {
    let fixture = Fixture::new().await;
    fixture
        .store
        .set_from_page("ui.theme", &json!("light"))
        .await
        .unwrap();

    assert_eq!(fixture.store.current().theme, Theme::Light);
    let again = Fixture::open(&fixture.file).await;
    assert_eq!(again.current().theme, Theme::Light);
}

#[tokio::test]
async fn bad_values_are_refused_and_change_nothing() {
    let fixture = Fixture::new().await;
    let before = fixture.store.current();
    for (key, value) in [
        ("ui.theme", json!("blue")),
        ("ui.theme", json!(null)),
        ("ui.language", json!("en_US")),
        ("ui.language", json!("")),
        ("ui.text_scale", json!(95)),
        ("ui.text_scale", json!(160)),
        ("ui.text_scale", json!(-10)),
        ("ui.text_scale", json!("100")),
        ("search.exact", json!(1)),
        ("playback.quality", json!("144")),
        ("playback.watched_threshold", json!(49)),
        ("playback.subtitle_scale", json!(2.1)),
        ("playback.subtitle_color", json!("white")),
        ("playback.subtitle_color", json!("#FFF")),
        ("players.mpv_extra_args", json!("--fs")),
        ("players.mpv_extra_args", json!(["a\0b"])),
        ("players.mpv_key_skip", json!("")),
        ("players.mpv_key_skip", json!("a quit")),
        ("network.proxy", json!("ftp://proxy.example")),
        ("network.proxy", json!("proxy.example:8080")),
        ("no.such_key", json!(true)),
    ] {
        let error = fixture.store.set_from_page(key, &value).await.unwrap_err();
        let error = serde_json::to_value(CommandError::from(error)).unwrap();
        assert_eq!(error["code"], "app.setting_invalid", "{key} = {value}");
        assert_eq!(error["params"]["key"], key);
    }
    assert_eq!(fixture.store.current(), before);
    assert_eq!(fixture.rows().await, []);
}

#[tokio::test]
async fn good_values_at_the_limits_are_taken() {
    let fixture = Fixture::new().await;
    for (key, value) in [
        ("ui.language", json!("pt-BR")),
        ("ui.text_scale", json!(90)),
        ("ui.text_scale", json!(150)),
        ("playback.quality", json!("1080")),
        ("playback.subtitle_scale", json!(2)),
        ("playback.subtitle_color", json!("#ffcc00")),
        ("trackers.pull_interval_min", json!(240)),
        ("network.proxy", json!("socks5://user:pass@127.0.0.1:1080")),
        ("network.proxy", json!("")),
        ("storage.image_cache_mb", json!(5000)),
    ] {
        let set = fixture.store.set_from_page(key, &value).await;
        assert!(set.is_ok(), "{key} = {value}: {set:?}");
    }
}

/// What a key takes, and what it refuses.
type Cases = (Vec<Value>, Vec<Value>);

/// Every key the settings screen writes so far: what it takes, and what it refuses.
#[tokio::test]
async fn each_key_of_the_screen_takes_its_values_and_refuses_others() {
    let fixture = Fixture::new().await;
    let choice = |texts: &[&str]| texts.iter().map(|text| json!(text)).collect::<Vec<_>>();
    let switch = || {
        (
            vec![json!(true), json!(false)],
            vec![json!(1), json!("on"), json!(null)],
        )
    };
    let key_name = || {
        (
            choice(&[
                "TAB",
                "n",
                "N",
                "+",
                "Ctrl++",
                "Shift+n",
                "ctrl+alt+PGDWN",
                "esc",
                "F12",
                "KP_ENTER",
                "MBTN_RIGHT",
                "XF86_NEXT",
            ]),
            choice(&[
                "", "a quit", "TABB", "Ctrl+", "Hyper+n", "ab", "F25", "UNMAPPED",
            ]),
        )
    };
    let mut table: Vec<(&str, Cases)> = vec![
        (
            "ui.language",
            (
                choice(&["system", "en", "pt-BR"]),
                vec![json!("en_US"), json!(""), json!(1)],
            ),
        ),
        (
            "ui.theme",
            (
                choice(&["dark", "light", "system"]),
                vec![json!("blue"), json!(null)],
            ),
        ),
        (
            "ui.title_language",
            (
                choice(&["english", "romaji", "native"]),
                choice(&["kanji", ""]),
            ),
        ),
        (
            "ui.text_scale",
            (
                vec![json!(90), json!(100), json!(150)],
                vec![json!(80), json!(95), json!(160), json!(-10), json!("100")],
            ),
        ),
        (
            "ui.reduce_motion",
            (choice(&["system", "on", "off"]), choice(&["auto"])),
        ),
        (
            "ui.start_screen",
            (
                choice(&["home", "library", "discover", "watchlist"]),
                choice(&["search", "downloads"]),
            ),
        ),
        (
            "home.rows",
            (
                vec![
                    json!([]),
                    json!([{"row": "season", "shown": true}, {"row": "top10", "shown": false}]),
                ],
                vec![
                    json!("season"),
                    json!(["season"]),
                    json!([{"row": "season"}]),
                    json!([{"row": "watchlist", "shown": true}]),
                    json!([{"row": "season", "shown": true}, {"row": "season", "shown": false}]),
                ],
            ),
        ),
        ("search.exact", switch()),
        ("search.remember", switch()),
        (
            "playback.default_backend",
            (
                choice(&["embedded", "mpv", "vlc", "syncplay", "custom"]),
                choice(&["mplayer", "iina"]),
            ),
        ),
        ("playback.mode", (choice(&["sub", "dub"]), choice(&["raw"]))),
        (
            "playback.quality",
            (
                choice(&["best", "worst", "1080", "720", "480", "360"]),
                vec![json!("144"), json!(1080)],
            ),
        ),
        (
            "playback.resume",
            (choice(&["ask", "always", "never"]), choice(&["sometimes"])),
        ),
        (
            "playback.watched_threshold",
            (
                vec![json!(50), json!(95)],
                vec![json!(49), json!(96), json!(85.5), json!("85")],
            ),
        ),
        ("playback.auto_next", switch()),
        (
            "playback.auto_next_seconds",
            (vec![json!(0), json!(30)], vec![json!(31), json!(-1)]),
        ),
        ("playback.auto_skip_intro", switch()),
        ("playback.auto_skip_outro", switch()),
        ("playback.auto_skip_recap", switch()),
        ("playback.skip_times", switch()),
        ("playback.subtitles", switch()),
        (
            "playback.subtitle_scale",
            (
                vec![json!(0.5), json!(1.25), json!(2)],
                vec![json!(0.4), json!(2.1), json!("1")],
            ),
        ),
        (
            "playback.volume",
            (
                vec![json!(0), json!(100)],
                vec![json!(101), json!(-1), json!(50.5)],
            ),
        ),
        (
            "playback.speed",
            (
                vec![json!(0.5), json!(1.25), json!(2)],
                vec![json!(0.4), json!(2.5)],
            ),
        ),
        ("playback.remember_speed", switch()),
        ("players.mpv_flatpak", switch()),
        (
            "players.mpv_extra_args",
            (
                vec![
                    json!([]),
                    json!(["--fs"]),
                    json!(["-fs", "--volume=50", "--title=a b"]),
                ],
                vec![
                    json!("--fs"),
                    json!(["video.mkv"]),
                    json!(["--"]),
                    json!(["--{"]),
                    json!(["-"]),
                    json!(["--fs", "50"]),
                    json!(["--a\0b"]),
                    json!([1]),
                ],
            ),
        ),
        (
            "players.custom_name",
            (choice(&["Custom", "My player"]), choice(&["", "   "])),
        ),
        (
            "players.custom_command",
            (
                vec![
                    json!([]),
                    json!(["player"]),
                    json!(["player", "--", "{url}", ""]),
                ],
                vec![
                    json!("player"),
                    json!([""]),
                    json!(["", "{url}"]),
                    json!(["a\0b"]),
                ],
            ),
        ),
        ("library.auto_add", switch()),
        ("library.auto_complete", switch()),
        (
            "library.continue_days",
            (
                vec![json!(30), json!(365)],
                vec![json!(29), json!(366), json!(-30)],
            ),
        ),
    ];
    for key in [
        "players.mpv_key_skip",
        "players.mpv_key_next",
        "players.mpv_key_cancel_next",
    ] {
        table.push((key, key_name()));
    }

    for (key, (taken, refused)) in table {
        for value in refused {
            let before = fixture.store.current();
            let set = fixture.store.set_from_page(key, &value).await;
            assert!(set.is_err(), "{key} takes {value}");
            assert_eq!(fixture.store.current(), before, "{key} = {value}");
        }
        for value in taken {
            let set = fixture.store.set_from_page(key, &value).await;
            assert!(set.is_ok(), "{key} = {value}: {set:?}");
        }
    }
}

#[tokio::test]
async fn a_refusal_never_repeats_the_value() {
    let fixture = Fixture::new().await;
    let error = fixture
        .store
        .set_from_page("network.proxy", &json!("ftp://user:hunter2@proxy.example"))
        .await
        .unwrap_err();
    let error = format!("{:?} {:?}", error.to_string(), CommandError::from(error));
    assert!(!error.contains("hunter2"), "{error}");
}

#[tokio::test]
async fn the_page_cannot_name_a_path_or_change_what_the_host_keeps() {
    let fixture = Fixture::new().await;
    let store = &fixture.store;
    let path = json!(AN_ABSOLUTE_PATH);
    for (key, value) in [
        ("players.mpv_path", &path),
        ("players.vlc_path", &path),
        ("updates.skipped_version", &json!("1.0.0")),
        ("updates.last_app_check", &json!(0)),
        ("ui.host_strings", &json!({})),
    ] {
        assert!(store.set_from_page(key, value).await.is_err(), "{key}");
    }

    store.set("players.mpv_path", &path).await.unwrap();
    assert_eq!(store.current().mpv_path, AN_ABSOLUTE_PATH);
    store
        .set_from_page("players.mpv_path", &json!(""))
        .await
        .unwrap();
    assert_eq!(store.current().mpv_path, "");
}

#[tokio::test]
async fn stored_rows_that_make_no_sense_are_ignored_and_kept() {
    let fixture = Fixture::new().await;
    fixture.insert("future.key", "{\"a\":1}").await;
    fixture.insert("ui.theme", "\"sepia\"").await;
    fixture.insert("ui.text_scale", "not json").await;
    fixture.insert("search.exact", "true").await;

    let store = Fixture::open(&fixture.file).await;

    assert_eq!(store.current().theme, Theme::Dark);
    assert_eq!(store.current().text_scale, 100);
    assert!(store.current().search_exact);
    assert_eq!(fixture.rows().await.len(), 4);
}

/// Version 0.1 wrote these. No version reads them any more (G73).
#[tokio::test]
async fn a_database_with_retired_settings_loads_and_keeps_them() {
    let fixture = Fixture::new().await;
    let retired = [
        ("downloads.folder", "\"/home/al/Videos/Moonreel\""),
        ("downloads.parallel", "4"),
        ("downloads.queue_paused", "true"),
        ("engine.pinned_pack", "\"5.2.4-1\""),
        ("engine.last_manifest_check", "1700000000"),
        ("library.anicli_writeback", "true"),
        ("notifications.download_finished", "false"),
        ("setup.anicli_import_offered", "true"),
    ];
    for (key, value) in retired {
        fixture.insert(key, value).await;
    }
    fixture.insert("playback.volume", "40").await;

    let store = Fixture::open(&fixture.file).await;

    assert_eq!(store.current().volume, 40);
    assert_eq!(fixture.rows().await.len(), retired.len() + 1);
    for (key, _) in retired {
        let refused = store.set_from_page(key, &json!(true)).await;
        assert!(refused.is_err(), "{key}");
    }
    // A reset of everything takes away what the settings screen can change, and nothing else.
    store.reset(None).await.unwrap();
    assert_eq!(fixture.rows().await.len(), retired.len());
}

#[tokio::test]
async fn a_stored_entry_that_is_no_option_is_left_out_alone() {
    let fixture = Fixture::new().await;
    fixture
        .insert("players.mpv_extra_args", r#"["--fs","film.mkv","--","-v"]"#)
        .await;

    let store = Fixture::open(&fixture.file).await;

    assert_eq!(store.current().mpv_extra_args, ["--fs", "-v"]);
    // The row is left as it is.
    assert!(fixture.rows().await[0].1.contains("film.mkv"));
}

#[tokio::test]
async fn a_reset_reaches_its_page_only_and_never_internal_or_unknown_rows() {
    let fixture = Fixture::new().await;
    let store = &fixture.store;
    fixture.insert("future.key", "1").await;
    for (key, value) in [
        ("ui.theme", json!("light")),
        ("playback.volume", json!(30)),
        ("playback.embedded_disabled_reason", json!("crashed")),
        ("updates.last_app_check", json!(7)),
    ] {
        store.set(key, &value).await.unwrap();
    }
    let stored = |rows: Vec<(String, String)>| -> Vec<String> {
        rows.into_iter().map(|(key, _)| key).collect()
    };

    store.reset(Some(Page::General)).await.unwrap();
    assert_eq!(store.current().theme, Theme::Dark);
    assert_eq!(store.current().volume, 30);
    assert_eq!(
        stored(fixture.rows().await),
        [
            "future.key",
            "playback.embedded_disabled_reason",
            "playback.volume",
            "updates.last_app_check"
        ]
    );

    // The page it is on can be reset; what only the host writes stays.
    store.reset(Some(Page::Players)).await.unwrap();
    assert_eq!(
        store.current().embedded_disabled_reason.as_deref(),
        Some("crashed")
    );

    store.reset(None).await.unwrap();
    let mut expected = Settings::defaults(&defaults());
    expected.embedded_disabled_reason = Some("crashed".into());
    assert_eq!(*store.current(), expected);
    assert_eq!(store.internal().last_app_check, Some(7));
    assert_eq!(
        stored(fixture.rows().await),
        [
            "future.key",
            "playback.embedded_disabled_reason",
            "updates.last_app_check"
        ]
    );
}

#[tokio::test]
async fn debug_ends_by_itself_after_a_day() {
    let fixture = Fixture::new().await;
    let store = Fixture::open(&fixture.file).await;
    store
        .set_from_page("advanced.log_level", &json!("debug"))
        .await
        .unwrap();
    let since = store.internal().debug_since.unwrap();
    const DAY: i64 = 24 * 60 * 60;

    // Time that has passed, a clock set back a little, and one set back far.
    // How long after the stamp, which every set to `debug` writes anew.
    for (after, ends) in [(0, false), (DAY - 1, false), (-60, false), (DAY, true)] {
        store
            .set_from_page("advanced.log_level", &json!("debug"))
            .await
            .unwrap();
        let now = store.internal().debug_since.unwrap() + after;
        assert_eq!(store.end_debug_if_due(now).await.unwrap(), ends, "{after}");
    }
    assert_eq!(store.current().log_level, LogLevel::Info);
    assert!(!store.end_debug_if_due(since + 2 * DAY).await.unwrap());

    store
        .set_from_page("advanced.log_level", &json!("debug"))
        .await
        .unwrap();
    let since = store.internal().debug_since.unwrap();
    assert!(store.end_debug_if_due(since - DAY).await.unwrap());
}

#[tokio::test]
async fn debug_without_a_time_of_its_start_ends_at_once() {
    let fixture = Fixture::new().await;
    fixture.insert("advanced.log_level", "\"debug\"").await;
    let store = Fixture::open(&fixture.file).await;

    assert!(store.end_debug_if_due(0).await.unwrap());
    assert_eq!(store.current().log_level, LogLevel::Info);
}
