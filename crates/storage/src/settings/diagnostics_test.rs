// SPDX-License-Identifier: GPL-3.0-or-later

use serde_json::{Value, json};

use super::*;
use crate::settings::SettingsDefaults;

/// A full path of the system the test runs on: Windows wants a drive in front.
fn full(path: &str) -> String {
    let drive = if cfg!(windows) { "C:" } else { "" };
    format!("{drive}{path}")
}

fn defaults() -> Settings {
    Settings::defaults(&SettingsDefaults {
        downloads_folder: full("/home/al/Videos/Moonreel"),
        pre_release: true,
    })
}

#[test]
fn every_text_setting_has_been_decided_about() {
    let values = serde_json::to_value(defaults()).unwrap();
    // Keys whose text is named by the match in `for_diagnostics`.
    let apart = [
        "network.proxy",
        "downloads.folder",
        "downloads.temp_dir",
        "downloads.template",
        "players.mpv_extra_args",
        "players.custom_command",
    ];
    // Text that may only be called set or empty.
    let kept_back = [
        "players.custom_name",
        "trackers.anilist_client_id",
        "trackers.mal_client_id",
        "updates.skipped_version",
    ];
    for info in Settings::KEYS {
        let value = &values[info.key];
        let is_text = matches!(value, Value::String(_) | Value::Array(_) | Value::Null);
        let decided = WRITTEN.contains(&info.key)
            || PROGRAMS.contains(&info.key)
            || apart.contains(&info.key)
            || kept_back.contains(&info.key);
        assert!(!is_text || decided, "decide what {} shows", info.key);
    }
}

#[test]
fn nothing_about_the_owner_is_written() {
    let mut settings = defaults();
    for (key, value) in [
        (
            "network.proxy",
            json!("socks5://pat:hunter22@proxy.corp.lan:1080"),
        ),
        ("downloads.folder", json!(full("/run/media/pat/Stick"))),
        ("downloads.temp_dir", json!(full("/home/al/secret-project"))),
        (
            "downloads.template",
            json!("Pat Smith/{title} Episode {episode}.mp4"),
        ),
        ("players.mpv_path", json!(full("/home/al/tools/mpv"))),
        (
            "players.mpv_extra_args",
            json!(["--http-header-fields=Cookie: abc"]),
        ),
        ("players.custom_name", json!("Pat's player")),
        (
            "players.custom_command",
            json!(["/opt/x/player", "--key=abc", "{url}"]),
        ),
        ("trackers.anilist_client_id", json!("12345678")),
    ] {
        assert_eq!(settings.apply(key, &value), Ok(()), "{key}");
    }
    let written = settings.for_diagnostics(&defaults(), Some(Path::new(&full("/home/al"))));
    // The values only: several keys hold "path".
    let text = serde_json::to_string(&written.values().collect::<Vec<_>>()).unwrap();
    for private in [
        "pat", "Pat", "hunter", "corp", "Stick", "secret", "Cookie", "abc", "1234", "tools",
    ] {
        assert!(!text.contains(private), "{private} in {text}");
    }
    assert_eq!(written["network.proxy"], "set (socks5, with sign-in)");
    assert_eq!(written["downloads.folder"], "set, elsewhere");
    assert_eq!(written["downloads.temp_dir"], "set, under the home folder");
    assert_eq!(written["players.mpv_path"], "set (mpv)");
    assert_eq!(written["players.mpv_extra_args"], "1 argument");
    assert_eq!(
        written["players.custom_command"],
        "set (player), 2 arguments"
    );
    assert_eq!(written["players.custom_name"], "set");
    assert_eq!(written["playback.volume"], 100);
    assert_eq!(written.len(), Settings::KEYS.len());
}
