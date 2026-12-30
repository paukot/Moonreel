// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::path::Path;

use moonreel_player::LocalFile;
use moonreel_player::args::{
    MpvOptions, custom_command_line, mpv_command_line, mpv_options, mpv_play_command_line,
    syncplay_command_line, vlc_command_line,
};
use moonreel_player::port::Media;
use moonreel_tools::process::Arg;
use moonreel_tools::version::Version;
use serde_json::{Value, json};

const PATH: &str = "/videos/Big Show/Big Show 2.5.mkv";

fn file() -> LocalFile {
    LocalFile {
        path: PATH.into(),
        ..LocalFile::default()
    }
}

fn media(file: &LocalFile) -> Media {
    Media::of("Big Show Episode 2.5".into(), file)
}

/// The value of a property that is written before every load.
fn value(options: &MpvOptions, name: &str) -> Option<Value> {
    let mut found = options.properties.iter().filter(|(one, _)| *one == name);
    let (_, value) = found.next().unwrap();
    assert!(found.next().is_none());
    value.clone()
}

#[test]
fn a_file_alone_takes_back_what_the_last_one_set() {
    let options = mpv_options(&media(&file()));
    assert_eq!(value(&options, "sub-files"), None);
    let expected = [
        ("force-media-title", json!("Big Show Episode 2.5")),
        ("start", json!("none")),
        ("resume-playback", json!(false)),
        ("aid", json!("auto")),
        ("sid", json!("auto")),
        ("sub-visibility", json!(true)),
        ("sub-scale", json!(1.0)),
        ("sub-delay", json!(0.0)),
        ("audio-delay", json!(0.0)),
        ("volume", json!(100)),
        ("mute", json!(false)),
        ("speed", json!(1.0)),
        ("pause", json!(false)),
    ];
    for (name, expected) in &expected {
        assert_eq!(value(&options, name).as_ref(), Some(expected), "{name}");
    }
    assert_eq!(options.properties.len(), 1 + expected.len());
    // The player must not look for subtitle files itself.
    assert_eq!(options.load, [("sub-auto", "no")]);
}

#[test]
fn the_subtitle_files_reach_the_player_whole() {
    let awkward = [
        "/videos/a b.ass",
        "/videos/it's \"quoted\".srt",
        "/videos/100%25/%7Epath.vtt",
        "/videos/a:b;c,d.ass",
        "/videos/x=1&y=$(id)`id`.srt",
    ];
    for path in awkward {
        let options = mpv_options(&media(&LocalFile {
            sidecar: Some(path.into()),
            extra_sidecars: vec![format!("{path}.2")],
            ..file()
        }));
        // A list stays a list. Joined into one text, a path with a separator in it would break.
        let both = json!([path, format!("{path}.2")]);
        assert_eq!(value(&options, "sub-files"), Some(both));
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
        ..media(&file())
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
        let line = words(&mpv_play_command_line(&[], version, &media(&file())));
        assert_eq!(line.contains(&autocreate), expected, "{version:?}");
    }
}

// Command lines. A path and a title are text from elsewhere: none may become a second argument,
// an option or a placeholder.

const AWKWARD: &str = "/videos/a b/%20,x:y/'\"q\" #1 {referer}.mkv";
const SUBTITLES: &str = "/videos/a b/sub title, 1:2 #cut.en.ass";

fn awkward() -> LocalFile {
    LocalFile {
        path: AWKWARD.into(),
        sidecar: Some(SUBTITLES.into()),
        ..LocalFile::default()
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

fn of_show(file: &LocalFile) -> Media {
    Media {
        show: "-Big \"Show\" {url}".into(),
        episode: "2.5".into(),
        ..media(file)
    }
}

const OWN_INSTANCE: [&str; 2] = ["--no-one-instance", "--play-and-exit"];

#[test]
fn vlc_is_told_the_file_and_only_its_own_subtitles() {
    let cases = [
        (
            media(&file()),
            vec![
                "--meta-title=Big Show Episode 2.5",
                "--no-sub-autodetect-file",
                PATH,
            ],
        ),
        (
            Media {
                start: 61.5,
                ..media(&awkward())
            },
            vec![
                "--meta-title=Big Show Episode 2.5",
                "--start-time=61.5",
                "--no-sub-autodetect-file",
                // Not as an input slave, which VLC would split at the `#`.
                "--sub-file=/videos/a b/sub title, 1:2 #cut.en.ass",
                AWKWARD,
            ],
        ),
    ];
    for (media, expected) in cases {
        let expected: Vec<_> = OWN_INSTANCE.into_iter().chain(expected).collect();
        assert_eq!(words(&vlc_command_line(&media)), expected);
    }
}

#[test]
fn syncplay_passes_on_what_follows_the_dashes_to_its_player() {
    let plain = words(&syncplay_command_line(&media(&file())));
    assert_eq!(
        plain,
        [
            PATH,
            "--",
            "--sub-auto=no",
            "--force-media-title=Big Show Episode 2.5",
        ]
    );
    let full = Media {
        start: 90.0,
        ..media(&awkward())
    };
    assert_eq!(
        words(&syncplay_command_line(&full)),
        [
            AWKWARD,
            "--",
            "--sub-auto=no",
            "--sub-file=/videos/a b/sub title, 1:2 #cut.en.ass",
            "--force-media-title=Big Show Episode 2.5",
            "--start=90",
        ]
    );
}

#[test]
fn each_placeholder_stays_inside_its_argument() {
    let template: Vec<String> = [
        "/opt/my player/{url}",
        "{url}",
        "--sub={subtitle}",
        "{title}|{episode}",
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
            AWKWARD,
            "--sub=/videos/a b/sub title, 1:2 #cut.en.ass",
            "-Big \"Show\" {url}|2.5",
            SUBTITLES,
            "{unknown} {url -Big \"Show\" {url}",
            "",
            "100%",
        ]
    );
}

#[test]
fn an_argument_that_is_only_an_empty_placeholder_is_left_out() {
    let template: Vec<String> = ["cast", "{subtitle}", "--sub={subtitle}", "{url}"]
        .map(String::from)
        .into();

    let (_, args) = custom_command_line(&template, &media(&file())).unwrap();

    assert_eq!(words(&args), ["--sub=", PATH]);
    assert_eq!(custom_command_line(&[], &media(&file())), None);
}

/// A command written for version 0.1 may name what only a stream had.
#[test]
fn the_placeholders_of_a_stream_are_empty() {
    let template: Vec<String> = [
        "cast",
        "{referer}",
        "{origin}",
        "{audio}",
        "--referrer={referer}",
        "{url}",
    ]
    .map(String::from)
    .into();

    let (_, args) = custom_command_line(&template, &media(&awkward())).unwrap();

    assert_eq!(words(&args), ["--referrer=", AWKWARD]);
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
        "--sub-files-append=/videos/a b/sub title, 1:2 #cut.en.ass",
        "--force-media-title=Big Show Episode 2.5",
        "--start=30",
        "--resume-playback=no",
        "--aid=auto",
        "--sid=auto",
        "--sub-visibility=no",
        "--sub-scale=1.0",
        "--sub-delay=0.0",
        "--audio-delay=0.0",
        "--volume=100",
        "--mute=no",
        "--speed=1.0",
        "--pause=no",
        "--sub-auto=no",
        // What follows is a file, however it begins.
        "--",
        AWKWARD,
    ];
    assert_eq!(words, expected);
}
