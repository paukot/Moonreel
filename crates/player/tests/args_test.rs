// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::path::Path;

use moonreel_common::ids::StreamLink;
use moonreel_player::args::{MpvOptions, mpv_command_line, mpv_options};
use moonreel_player::port::Media;
use moonreel_tools::process::Arg;
use serde_json::{Value, json};

fn link() -> StreamLink {
    StreamLink {
        quality: "1080p".into(),
        server: "a".into(),
        url: "https://example.invalid/master.m3u8".into(),
        referer: None,
        origin: None,
        hls: false,
        audio_url: None,
        subtitle_url: None,
    }
}

fn media(link: &StreamLink) -> Media {
    Media::of("Big Show Episode 2.5".into(), link)
}

/// The value of a property that is written before every load.
fn value(options: &MpvOptions, name: &str) -> Option<Value> {
    let mut found = options.properties.iter().filter(|(one, _)| *one == name);
    let (_, value) = found.next().unwrap();
    assert!(found.next().is_none());
    value.clone()
}

#[test]
fn a_plain_link_takes_back_what_the_last_one_set() {
    let options = mpv_options(&media(&link()));
    for name in ["referrer", "http-header-fields", "audio-files", "sub-files"] {
        assert_eq!(value(&options, name), None, "{name}");
    }
    let expected = [
        ("force-media-title", json!("Big Show Episode 2.5")),
        ("start", json!("none")),
        ("resume-playback", json!(false)),
        ("aid", json!("auto")),
        ("sid", json!("auto")),
        ("sub-visibility", json!(true)),
        ("sub-scale", json!(1.0)),
        ("volume", json!(100)),
        ("mute", json!(false)),
        ("speed", json!(1.0)),
        ("pause", json!(false)),
    ];
    for (name, expected) in &expected {
        assert_eq!(value(&options, name).as_ref(), Some(expected), "{name}");
    }
    assert_eq!(options.properties.len(), 4 + expected.len());
    assert_eq!(options.load, []);
}

#[test]
fn addresses_reach_the_player_whole() {
    let awkward = [
        "https://example.invalid/a b.m3u8",
        "https://example.invalid/it's \"quoted\"",
        "https://example.invalid/100%25/%7Epath",
        "https://example.invalid:8443/a:b;c,d",
        "https://example.invalid/?x=1&y=$(id)`id`",
    ];
    for address in awkward {
        let text = || Some(address.to_owned());
        let options = mpv_options(&media(&StreamLink {
            referer: text(),
            origin: text(),
            audio_url: text(),
            subtitle_url: text(),
            ..link()
        }));
        assert_eq!(value(&options, "referrer"), Some(json!(address)));
        assert_eq!(value(&options, "audio-files"), Some(json!([address])));
        assert_eq!(value(&options, "sub-files"), Some(json!([address])));
        assert_eq!(
            value(&options, "http-header-fields"),
            Some(json!([format!("Origin: {address}")]))
        );
    }
}

#[test]
fn hls_is_forced_only_without_a_subtitle_file() {
    let subtitle = Some("https://example.invalid/subs.vtt".to_owned());
    let rows = [
        (false, None, false),
        (true, None, true),
        (true, subtitle.clone(), false),
        (false, subtitle, false),
    ];
    for (hls, subtitle_url, forced) in rows {
        let options = mpv_options(&media(&StreamLink {
            hls,
            subtitle_url,
            ..link()
        }));
        let expected: &[_] = if forced {
            &[("demuxer-lavf-format", "hls")]
        } else {
            &[]
        };
        assert_eq!(options.load, expected);
        // Never as a property, not even to take it back.
        let names = options.properties.iter().map(|(name, _)| *name);
        assert!(!names.into_iter().any(|name| name == "demuxer-lavf-format"));
    }
}

#[test]
fn the_state_of_the_session_goes_with_the_file() {
    let options = mpv_options(&Media {
        start: 734.25,
        paused: true,
        volume: 35,
        muted: true,
        speed: 1.5,
        subtitles_visible: false,
        subtitle_scale: 0.75,
        ..media(&link())
    });
    let expected = [
        ("start", json!("734.25")),
        ("pause", json!(true)),
        ("volume", json!(35)),
        ("mute", json!(true)),
        ("speed", json!(1.5)),
        ("sub-visibility", json!(false)),
        ("sub-scale", json!(0.75)),
    ];
    for (name, expected) in expected {
        assert_eq!(value(&options, name), Some(expected), "{name}");
    }
}

#[test]
fn the_users_arguments_cannot_take_away_the_control() {
    let users = [
        "--fs",
        "a film.mkv",
        "--input-ipc-server=/tmp/mine",
        "--idle=no",
        "--",
        "-",
        "--{",
        "--}",
        "",
        "--script=/home/someone/a b.lua",
        "-v",
        "-vo",
        "gpu",
        "-{",
    ]
    .map(String::from);

    let line = mpv_command_line(&users, Path::new("/run/a b.sock"));

    let user = |text: &str| Arg::User(text.into());
    assert_eq!(
        line,
        [
            user("--fs"),
            user("--input-ipc-server=/tmp/mine"),
            user("--idle=no"),
            user("--script=/home/someone/a b.lua"),
            user("--v"),
            user("--vo"),
            Arg::plain("--idle=yes"),
            Arg::plain("--force-window=immediate"),
            Arg::plain("--keep-open=no"),
            Arg::plain("--no-terminal"),
            Arg::plain("--input-ipc-server=/run/a b.sock"),
        ]
    );
}
