// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::path::Path;

use moonreel_common::ids::StreamLink;
use moonreel_player::LocalFile;
use moonreel_player::args::{
    MpvOptions, custom_command_line, mpv_command_line, mpv_options, mpv_play_command_line,
    syncplay_command_line, vlc_command_line,
};
use moonreel_player::port::Media;
use moonreel_tools::process::Arg;
use moonreel_tools::version::Version;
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

    let version = Some(Version(0, 42, 0));
    let line = mpv_command_line(&users, version, Path::new("/run/a b.sock"));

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
            Arg::plain("--script-opts-append=autoload-disabled=yes"),
            Arg::plain("--autocreate-playlist=no"),
            Arg::plain("--no-terminal"),
            Arg::plain("--input-ipc-server=/run/a b.sock"),
        ]
    );
}

#[test]
fn an_mpv_is_not_given_an_option_it_does_not_know() {
    let cases = [
        (None, false),
        (Some(Version(0, 38, 0)), false),
        (Some(Version(0, 39, 0)), true),
    ];
    let autocreate = String::from("--autocreate-playlist=no");
    for (version, expected) in cases {
        let line = words(&mpv_command_line(&[], version, Path::new("/run/a.sock")));
        assert_eq!(line.contains(&autocreate), expected, "{version:?}");
        let line = words(&mpv_play_command_line(&[], version, &media(&link())));
        assert_eq!(line.contains(&autocreate), expected, "{version:?}");
    }
}

// Command lines. A stream's values are text from elsewhere: none may become a second argument,
// an option or a placeholder.

const URL: &str = "https://example.invalid/a b/%20,x:y/'\"q\".m3u8?t=1&u={referer}";

fn awkward() -> StreamLink {
    StreamLink {
        url: URL.into(),
        referer: Some("https://example.invalid/r %,:'\"".into()),
        origin: Some("https://example.invalid".into()),
        hls: true,
        audio_url: Some("https://example.invalid/audio,1:2.m3u8".into()),
        subtitle_url: Some("https://example.invalid/sub title.vtt#cut".into()),
        ..link()
    }
}

fn words(args: &[Arg]) -> Vec<String> {
    let word = |arg: &Arg| match arg {
        Arg::Plain(value) => value.to_string_lossy().into_owned(),
        Arg::Query(value) | Arg::Title(value) | Arg::User(value) | Arg::Stream(value) => {
            value.clone()
        }
    };
    args.iter().map(word).collect()
}

fn of_show(link: &StreamLink) -> Media {
    Media {
        show: "-Big \"Show\" {url}".into(),
        episode: "2.5".into(),
        ..media(link)
    }
}

/// VLC on macOS does not know the option.
fn own_instance() -> Vec<&'static str> {
    if cfg!(target_os = "macos") {
        vec!["--play-and-exit"]
    } else {
        vec!["--no-one-instance", "--play-and-exit"]
    }
}

#[test]
fn vlc_is_told_the_stream_the_referrer_and_the_other_files() {
    let cases = [
        (
            media(&link()),
            vec![
                "--meta-title=Big Show Episode 2.5",
                "https://example.invalid/master.m3u8",
            ],
        ),
        (
            Media {
                start: 61.5,
                ..media(&awkward())
            },
            vec![
                "--http-referrer=https://example.invalid/r %,:'\"",
                "--meta-title=Big Show Episode 2.5",
                "--start-time=61.5",
                URL,
                ":input-slave=https://example.invalid/sub title.vtt\
                 #https://example.invalid/audio,1:2.m3u8",
            ],
        ),
        (
            media(&StreamLink {
                audio_url: Some("https://example.invalid/audio.m3u8".into()),
                ..link()
            }),
            vec![
                "--meta-title=Big Show Episode 2.5",
                "https://example.invalid/master.m3u8",
                ":input-slave=https://example.invalid/audio.m3u8",
            ],
        ),
    ];
    for (media, expected) in cases {
        let expected: Vec<_> = own_instance().into_iter().chain(expected).collect();
        assert_eq!(words(&vlc_command_line(&media)), expected);
    }
}

#[test]
fn syncplay_passes_on_what_follows_the_dashes_to_its_player() {
    let plain = words(&syncplay_command_line(&media(&link())));
    assert_eq!(
        plain,
        [
            "https://example.invalid/master.m3u8",
            "--",
            "--force-media-title=Big Show Episode 2.5",
        ]
    );
    // A forced format would apply to the subtitle file too.
    let full = Media {
        start: 90.0,
        ..media(&awkward())
    };
    assert_eq!(
        words(&syncplay_command_line(&full)),
        [
            URL,
            "--",
            "--referrer=https://example.invalid/r %,:'\"",
            "--http-header-fields=Origin: https://example.invalid",
            "--audio-file=https://example.invalid/audio,1:2.m3u8",
            "--sub-file=https://example.invalid/sub title.vtt#cut",
            "--force-media-title=Big Show Episode 2.5",
            "--start=90",
        ]
    );
    let hls = StreamLink {
        hls: true,
        ..link()
    };
    let hls = words(&syncplay_command_line(&media(&hls)));
    assert_eq!(hls[2], "--demuxer-lavf-format=hls");
}

#[test]
fn each_placeholder_stays_inside_its_argument() {
    let template: Vec<String> = [
        "/opt/my player/{url}",
        "{url}",
        "--referrer={referer}",
        "{title}|{episode}|{origin}",
        "{audio}",
        "{subtitle}",
        "{unknown} {url {title}",
        "",
        "100%",
    ]
    .map(String::from)
    .into();

    let (program, args) = custom_command_line(&template, &of_show(&awkward())).unwrap();

    // What runs is what the user wrote.
    assert_eq!(program, Path::new("/opt/my player/{url}"));
    assert_eq!(
        words(&args),
        [
            URL,
            "--referrer=https://example.invalid/r %,:'\"",
            "-Big \"Show\" {url}|2.5|https://example.invalid",
            "https://example.invalid/audio,1:2.m3u8",
            "https://example.invalid/sub title.vtt#cut",
            "{unknown} {url -Big \"Show\" {url}",
            "",
            "100%",
        ]
    );
}

#[test]
fn an_argument_that_is_only_an_empty_placeholder_is_left_out() {
    let template: Vec<String> = ["cast", "{referer}", "--sub={subtitle}", "{audio}", "{url}"]
        .map(String::from)
        .into();

    let (_, args) = custom_command_line(&template, &media(&link())).unwrap();

    assert_eq!(
        words(&args),
        ["--sub=", "https://example.invalid/master.m3u8"]
    );
    assert_eq!(custom_command_line(&[], &media(&link())), None);
}

#[test]
fn mpv_without_a_socket_gets_the_file_on_its_command_line() {
    let media = Media {
        start: 30.0,
        subtitles_visible: false,
        ..media(&awkward())
    };
    let users = ["--mute=yes".to_string(), "file.mkv".to_string()];

    let words = words(&mpv_play_command_line(&users, None, &media));

    let expected = [
        "--mute=yes",
        "--force-window=immediate",
        "--keep-open=no",
        "--script-opts-append=autoload-disabled=yes",
        "--no-terminal",
        "--referrer=https://example.invalid/r %,:'\"",
        "--http-header-fields-append=Origin: https://example.invalid",
        "--audio-files-append=https://example.invalid/audio,1:2.m3u8",
        "--sub-files-append=https://example.invalid/sub title.vtt#cut",
        "--force-media-title=Big Show Episode 2.5",
        "--start=30",
        "--resume-playback=no",
        "--aid=auto",
        "--sid=auto",
        "--sub-visibility=no",
        "--sub-scale=1.0",
        "--volume=100",
        "--mute=no",
        "--speed=1.0",
        "--pause=no",
        "--",
        URL,
    ];
    assert_eq!(words, expected);
}

#[test]
fn a_downloaded_file_brings_only_its_own_subtitles() {
    const PATH: &str = "/videos/It's 100% #1, a: ü.mp4";
    const SUBTITLES: &str = "/videos/It's 100% #1, a: ü.en.vtt";
    let file = LocalFile {
        path: PATH.into(),
        sidecar: Some(SUBTITLES.into()),
        ..LocalFile::default()
    };
    let media = Media::of_file("Big Show Episode 1".into(), &file);

    let options = mpv_options(&media);
    assert_eq!(value(&options, "sub-files"), Some(json!([SUBTITLES])));
    for name in ["referrer", "http-header-fields", "audio-files"] {
        assert_eq!(value(&options, name), None, "{name}");
    }
    assert_eq!(options.load, [("sub-auto", "no")]);
    let alone = words(&mpv_play_command_line(&[], None, &media));
    assert!(alone.contains(&"--sub-auto=no".into()));
    assert!(alone.ends_with(&["--".into(), PATH.into()]));

    let subtitles = format!("--sub-file={SUBTITLES}");
    let title = "Big Show Episode 1";
    let vlc = words(&vlc_command_line(&media));
    let own = [
        &format!("--meta-title={title}"),
        "--no-sub-autodetect-file",
        &subtitles,
        PATH,
    ];
    assert!(vlc.ends_with(&own.map(String::from)), "{vlc:?}");
    let syncplay = words(&syncplay_command_line(&media));
    let forced = format!("--force-media-title={title}");
    assert_eq!(syncplay, [PATH, "--", "--sub-auto=no", &subtitles, &forced]);

    let template = ["play", "{url}", "{subtitle}", "{referer}"].map(String::from);
    let (_, custom) = custom_command_line(&template, &media).unwrap();
    assert_eq!(words(&custom), [PATH, SUBTITLES]);
}
