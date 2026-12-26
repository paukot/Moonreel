// SPDX-License-Identifier: GPL-3.0-or-later

//! What the players of the mpv family are told for a file (docs/05-player.md, Arguments
//! Moonreel passes): the same as ani-cli tells them.

use std::path::Path;

use moonreel_tools::process::Arg;
use serde_json::{Value, json};

use crate::port::Media;

#[derive(Debug, Clone, PartialEq)]
pub struct MpvOptions {
    /// Written before every load, because mpv keeps them for the next file. None gives the
    /// property back the value it had when the player started, which is the user's own.
    pub properties: Vec<(&'static str, Option<Value>)>,
    /// Given with the `loadfile` command, and never written as properties: older versions
    /// cannot take `demuxer-lavf-format` back.
    pub load: Vec<(&'static str, &'static str)>,
}

/// The arguments that start mpv. The user's own come first: of two that set the same option
/// mpv takes the last, so none of them can take away what Moonreel needs to control it.
pub fn mpv_command_line(users: &[String], socket: &Path) -> Vec<Arg> {
    let options: Vec<_> = users.iter().filter_map(|entry| option(entry)).collect();
    if options.len() < users.len() {
        tracing::warn!(
            count = users.len() - options.len(),
            "extra mpv arguments that are no options are left out"
        );
    }
    let mut control = std::ffi::OsString::from("--input-ipc-server=");
    control.push(socket);
    let own = [
        "--idle=yes",
        "--force-window=immediate",
        "--keep-open=no",
        "--no-terminal",
    ];
    options
        .into_iter()
        .map(Arg::User)
        .chain(own.map(Arg::plain))
        .chain([Arg::Plain(control)])
        .collect()
}

/// With two dashes: after a single one mpv may take the next argument as the value, which would
/// be one of Moonreel's. None for a file to play, and for what changes how mpv reads the
/// arguments after it.
fn option(entry: &str) -> Option<String> {
    let name = entry.strip_prefix("--").or(entry.strip_prefix('-'))?;
    (!matches!(name, "" | "{" | "}")).then(|| format!("--{name}"))
}

pub fn mpv_options(media: &Media) -> MpvOptions {
    // Lists stay lists. Joined into one text, an address with a separator in it would break.
    let list = |entry: &Option<String>| entry.as_ref().map(|entry| json!([entry]));
    let origin = media
        .origin
        .as_ref()
        .map(|origin| format!("Origin: {origin}"));
    let start = if media.start > 0.0 {
        media.start.to_string()
    } else {
        "none".into()
    };
    // The exact condition of ani-cli: a forced format would apply to the subtitle file too.
    let force_hls = media.hls && media.subtitle_url.is_none();
    MpvOptions {
        properties: vec![
            ("referrer", media.referer.as_ref().map(|url| json!(url))),
            ("http-header-fields", list(&origin)),
            ("audio-files", list(&media.audio_url)),
            ("sub-files", list(&media.subtitle_url)),
            ("force-media-title", Some(json!(media.title))),
            ("start", Some(json!(start))),
            // A position kept by the user's own mpv would win over `start`.
            ("resume-playback", Some(json!(false))),
            ("aid", Some(json!("auto"))),
            ("sid", Some(json!("auto"))),
            ("sub-visibility", Some(json!(media.subtitles_visible))),
            ("sub-scale", Some(json!(media.subtitle_scale))),
            ("volume", Some(json!(media.volume))),
            ("mute", Some(json!(media.muted))),
            ("speed", Some(json!(media.speed))),
            ("pause", Some(json!(media.paused))),
        ],
        load: if force_hls {
            vec![("demuxer-lavf-format", "hls")]
        } else {
            Vec::new()
        },
    }
}
