// SPDX-License-Identifier: GPL-3.0-or-later

//! What the players of the mpv family are told for a file (docs/05-player.md, Arguments
//! Moonreel passes): the same as ani-cli tells them.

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
