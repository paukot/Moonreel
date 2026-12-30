// SPDX-License-Identifier: GPL-3.0-or-later

//! The settings as the diagnostics export may write them. Text is left out unless it is on the
//! list here: a setting that is added later cannot slip into a public report
//! (docs/10-errors-and-recovery.md, Diagnostics bundle).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use super::Settings;

/// Settings whose text is of a fixed set of words, or a key or a colour.
const WRITTEN: [&str; 24] = [
    "ui.language",
    "ui.theme",
    "ui.title_language",
    "ui.controller_mode",
    "ui.controller_remote",
    "ui.gamepad_glyphs",
    "ui.reduce_motion",
    "ui.start_screen",
    "home.rows",
    "playback.default_backend",
    "playback.mode",
    "playback.quality",
    "playback.resume",
    "playback.subtitle_color",
    "playback.audio_language",
    "playback.subtitle_language",
    "playback.hardware_decoding",
    "playback.embedded_disabled_reason",
    "players.mpv_key_skip",
    "players.mpv_key_next",
    "players.mpv_key_cancel_next",
    "trackers.primary",
    "updates.channel",
    "advanced.log_level",
];

/// Where the user has put a program. Only its file name is written.
const PROGRAMS: [&str; 3] = [
    "players.mpv_path",
    "players.vlc_path",
    "players.syncplay_path",
];

impl Settings {
    /// Every setting by its key, without anything that tells about its owner.
    pub fn for_diagnostics(&self) -> BTreeMap<&'static str, Value> {
        let values = serde_json::to_value(self).unwrap_or_default();
        Self::KEYS
            .iter()
            .map(|info| {
                let value = values.get(info.key).unwrap_or(&Value::Null);
                let written = match info.key {
                    "network.proxy" => proxy(&self.proxy).into(),
                    "players.mpv_extra_args" => count(self.mpv_extra_args.len()).into(),
                    "players.custom_command" => command(&self.custom_command).into(),
                    key if PROGRAMS.contains(&key) => program(value.as_str().unwrap_or("")).into(),
                    key if WRITTEN.contains(&key) => value.clone(),
                    // A switch or a number says nothing about its owner.
                    _ => match value {
                        Value::Bool(_) | Value::Number(_) | Value::Null => value.clone(),
                        Value::String(text) if text.is_empty() => "empty".into(),
                        _ => "set".into(),
                    },
                };
                (info.key, written)
            })
            .collect()
    }
}

/// The scheme of a proxy and whether it takes a sign-in: never its server or its password.
fn proxy(address: &str) -> String {
    if address.is_empty() {
        return "empty".into();
    }
    let (scheme, rest) = address.split_once("://").unwrap_or(("no scheme", address));
    let authority = rest.split('/').next().unwrap_or_default();
    let sign_in = if authority.contains('@') {
        "with"
    } else {
        "without"
    };
    format!("set ({scheme}, {sign_in} sign-in)")
}

fn program(path: &str) -> String {
    match Path::new(path).file_name() {
        Some(name) => format!("set ({})", name.to_string_lossy()),
        None => "empty".into(),
    }
}

fn command(words: &[String]) -> String {
    match words.split_first() {
        Some((first, rest)) => format!("{}, {}", program(first), count(rest.len())),
        None => "empty".into(),
    }
}

fn count(arguments: usize) -> String {
    match arguments {
        1 => "1 argument".into(),
        many => format!("{many} arguments"),
    }
}

#[cfg(test)]
#[path = "diagnostics_test.rs"]
mod diagnostics_test;
