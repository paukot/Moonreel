// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;

use moonreel_common::ids::StreamLink;
use moonreel_downloads::drivers::env::ToolEnv;
use moonreel_downloads::drivers::{ffmpeg, ytdlp};
use moonreel_tools::process::Arg;

fn link() -> StreamLink {
    StreamLink {
        quality: "1080p".into(),
        server: "a".into(),
        url: "-https://media.example/a b.m3u8".into(),
        referer: Some("https://page.example".into()),
        origin: Some("https://page.example".into()),
        hls: true,
        audio_url: None,
        subtitle_url: None,
    }
}

/// One on each line. What may not be logged is marked.
fn written(args: &[Arg]) -> String {
    let line = |arg: &Arg| match arg {
        Arg::Stream(text) => format!("secret: {text:?}"),
        Arg::Plain(text) => format!("{text:?}"),
        other => panic!("{other:?}"),
    };
    args.iter().map(line).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_arguments_of_yt_dlp() {
    let link = link();
    let options = ytdlp::Options {
        link: &link,
        connections: 8,
        speed_limit: 1000,
    };
    insta::assert_snapshot!(written(&ytdlp::args(&options)));
}

#[test]
fn a_speed_limit_is_for_the_whole_job() {
    let rate = |hls, connections, speed_limit| {
        let link = StreamLink { hls, ..link() };
        let args = ytdlp::args(&ytdlp::Options {
            link: &link,
            connections,
            speed_limit,
        });
        let text = written(&args);
        let mut lines = text
            .lines()
            .skip_while(|line| !line.contains("--limit-rate"));
        lines.nth(1).map(|line| line.trim_matches('"').to_owned())
    };
    assert_eq!(rate(true, 8, 1000).as_deref(), Some("128000"));
    // A single file comes over one connection.
    assert_eq!(rate(false, 8, 1000).as_deref(), Some("1024000"));
    assert_eq!(rate(true, 0, 1).as_deref(), Some("1024"));
    assert_eq!(rate(true, 8, 0), None);
}

#[test]
fn the_arguments_of_ffmpeg() {
    let with_audio = StreamLink {
        audio_url: Some("https://media.example/sound.m3u8".into()),
        ..link()
    };
    insta::assert_snapshot!(
        "ffmpeg_two_inputs",
        written(&ffmpeg::args(&with_audio, true))
    );
    let plain = StreamLink {
        referer: None,
        origin: None,
        ..link()
    };
    insta::assert_snapshot!("ffmpeg_one_input", written(&ffmpeg::args(&plain, false)));
    insta::assert_snapshot!("ffmpeg_remux", written(&ffmpeg::remux_args()));
}

#[test]
fn what_yt_dlp_needs_ffmpeg_for_is_known_in_any_capitals() {
    for line in [
        "WARNING: [hlsnative] extraction will be delegated to ffmpeg",
        "WARNING: [hlsnative] none is available; decryption will be performed natively",
        "WARNING: [hlsnative] none is available. Decryption will be performed natively",
        "WARNING: ffmpeg is not installed. The formats won't be merged",
    ] {
        assert!(ytdlp::needs_ffmpeg(line), "{line}");
    }
    assert!(!ytdlp::needs_ffmpeg("[hlsnative] Total fragments: 10"));
}

fn env(variables: &[(&str, &str)]) -> ToolEnv {
    let inherited: BTreeMap<_, _> = variables
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).into()))
        .collect();
    ToolEnv {
        inherited,
        home: "/home/a".into(),
        scratch: "/scratch".into(),
    }
}

fn pairs(env: Vec<(std::ffi::OsString, std::ffi::OsString)>) -> Vec<String> {
    let text = |value: std::ffi::OsString| value.into_string().unwrap();
    env.into_iter()
        .map(|(name, value)| format!("{}={}", text(name), text(value)))
        .collect()
}

const BASE: [&str; 5] = [
    "PATH=/bin",
    "HOME=/home/a",
    "TMPDIR=/scratch",
    "TEMP=/scratch",
    "LANG=C.UTF-8",
];

#[test]
fn a_tool_gets_no_other_variables_than_the_listed_ones() {
    let env = env(&[
        ("PATH", "/bin"),
        ("LC_ALL", "de_DE"),
        ("TOKEN", "x"),
        ("FFREPORT", "x"),
    ]);
    assert_eq!(pairs(env.for_files()), BASE);
    assert_eq!(pairs(env.for_ytdlp("")), BASE);
    assert_eq!(pairs(env.for_ffmpeg("").unwrap()), BASE);
}

#[test]
fn the_proxy_of_the_settings_comes_before_that_of_the_system() {
    let env = env(&[
        ("PATH", "/bin"),
        ("https_proxy", "http://system:1"),
        ("no_proxy", "localhost"),
    ]);
    let added = |env: Vec<_>| pairs(env)[BASE.len()..].to_vec();
    assert_eq!(
        added(env.for_ytdlp("socks5://own:2")),
        ["all_proxy=socks5://own:2"]
    );
    assert!(added(env.for_ytdlp("")).contains(&"https_proxy=http://system:1".into()));
    let ffmpeg = |proxy| added(env.for_ffmpeg(proxy).unwrap());
    assert_eq!(ffmpeg("http://own:2"), ["http_proxy=http://own:2"]);
    assert_eq!(
        ffmpeg(""),
        ["http_proxy=http://system:1", "no_proxy=localhost"]
    );
}

#[test]
fn ffmpeg_is_refused_with_a_proxy_that_it_would_go_past() {
    for proxy in ["socks5://a:1", "socks5h://a:1", "https://a:1"] {
        assert!(env(&[]).for_ffmpeg(proxy).is_err(), "{proxy}");
        for name in ["all_proxy", "ALL_PROXY", "https_proxy", "HTTPS_PROXY"] {
            let env = env(&[(name, proxy)]);
            assert!(env.for_ffmpeg("").is_err(), "{name} {proxy}");
            // The setting is in force then.
            assert!(env.for_ffmpeg("http://own:2").is_ok());
        }
    }
    let usable = env(&[("HTTPS_PROXY", "HTTP://a:1"), ("all_proxy", "")]);
    assert!(usable.for_ffmpeg("").is_ok());
    assert_eq!(
        env(&[("all_proxy", " ")]).for_ffmpeg(""),
        env(&[]).for_ffmpeg("")
    );
}
