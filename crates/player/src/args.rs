// SPDX-License-Identifier: GPL-3.0-or-later

//! What the players are told for a file (docs/05-player.md, Arguments Moonreel passes): the
//! same as ani-cli tells them. Each builds an argument list, never a command line for a shell.

use std::path::{Path, PathBuf};

use moonreel_tools::process::Arg;
use moonreel_tools::version::Version;
use serde_json::{Value, json};

use crate::port::Media;

/// The first mpv that can play the whole folder of a file by itself. An older one does not start
/// with an option it does not know.
const MAKES_PLAYLISTS: Version = Version(0, 39, 0);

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
pub fn mpv_command_line(users: &[String], version: Option<Version>, socket: &Path) -> Vec<Arg> {
    let options: Vec<_> = users.iter().filter_map(|entry| option(entry)).collect();
    if options.len() < users.len() {
        tracing::warn!(
            count = users.len() - options.len(),
            "extra mpv arguments that are no options are left out"
        );
    }
    let mut control = std::ffi::OsString::from("--input-ipc-server=");
    control.push(socket);
    options
        .into_iter()
        .map(Arg::User)
        .chain([Arg::plain("--idle=yes")])
        .chain(mpv_own(version))
        .chain([Arg::Plain(control)])
        .collect()
}

/// What every mpv is started with. It plays the one file it is given and never goes on to
/// another in the same folder, whatever the user's own mpv does: which episode is next, and when,
/// is for Moonreel to say. An mpv that does not tell its version may be an old one.
fn mpv_own(version: Option<Version>) -> impl Iterator<Item = Arg> {
    let makes_playlists = version.is_some_and(|version| version >= MAKES_PLAYLISTS);
    [
        "--force-window=immediate",
        "--keep-open=no",
        // For the script autoload.lua, which many have. Nothing happens without it.
        "--script-opts-append=autoload-disabled=yes",
    ]
    .into_iter()
    .chain(makes_playlists.then_some("--autocreate-playlist=no"))
    .chain(["--no-terminal"])
    .map(Arg::plain)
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
    let mut all_subs: Vec<&str> = Vec::new();
    if let Some(primary) = media.subtitle_url.as_deref() {
        all_subs.push(primary);
    }
    for extra in &media.extra_subtitles {
        all_subs.push(extra.as_str());
    }
    let sub_files = (!all_subs.is_empty()).then(|| json!(all_subs));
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
            ("sub-files", sub_files),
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
        } else if media.is_file {
            vec![("sub-auto", "no")]
        } else {
            Vec::new()
        },
    }
}

/// An mpv that cannot be controlled gets the file with everything it needs on its command line.
pub fn mpv_play_command_line(
    users: &[String],
    version: Option<Version>,
    media: &Media,
) -> Vec<Arg> {
    let options = mpv_options(media);
    let users = users.iter().filter_map(|entry| option(entry));
    let mut args: Vec<_> = users.map(Arg::User).collect();
    args.extend(mpv_own(version));
    for (name, value) in &options.properties {
        match value {
            None => {}
            // A list option splits what it is given in one piece, addresses included.
            Some(Value::Array(entries)) => args.extend(
                entries
                    .iter()
                    .map(|entry| Arg::plain(format!("--{name}-append={}", text(entry)))),
            ),
            Some(value) => args.push(Arg::plain(format!("--{name}={}", text(value)))),
        }
    }
    let load = options.load.iter();
    args.extend(load.map(|(name, value)| Arg::plain(format!("--{name}={value}"))));
    // What follows is a file, however it begins.
    args.extend([Arg::plain("--"), Arg::plain(&media.url)]);
    args
}

/// A value as mpv reads it on its command line.
fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(true) => "yes".into(),
        Value::Bool(false) => "no".into(),
        other => other.to_string(),
    }
}

pub fn vlc_command_line(media: &Media) -> Vec<Arg> {
    let mut args = Vec::new();
    // A VLC of its own: one that hands the file to another ends at once, and then nothing says
    // how long it was watched.
    args.push("--no-one-instance".into());
    args.push("--play-and-exit".into());
    args.extend(present(&media.referer).map(|url| format!("--http-referrer={url}")));
    args.push(format!("--meta-title={}", media.title));
    if media.start > 0.0 {
        args.push(format!("--start-time={}", media.start));
    }
    if media.is_file {
        args.push("--no-sub-autodetect-file".into());
        // Not as an input slave: a path may hold a `#`.
        args.extend(present(&media.subtitle_url).map(|path| format!("--sub-file={path}")));
        args.push(media.url.clone());
        return args.into_iter().map(Arg::plain).collect();
    }
    args.push(media.url.clone());
    // VLC splits the value at `#`, and a server is never sent what follows one in an address.
    let slaves: Vec<_> = [&media.subtitle_url, &media.audio_url]
        .into_iter()
        .filter_map(present)
        .map(|url| url.split('#').next().unwrap_or(url))
        .collect();
    if !slaves.is_empty() {
        args.push(format!(":input-slave={}", slaves.join("#")));
    }
    args.into_iter().map(Arg::plain).collect()
}

pub fn syncplay_command_line(media: &Media) -> Vec<Arg> {
    // What follows `--` goes to the player that Syncplay runs.
    let mut args = vec![media.url.clone(), "--".into()];
    args.extend(present(&media.referer).map(|url| format!("--referrer={url}")));
    let origin = present(&media.origin);
    args.extend(origin.map(|origin| format!("--http-header-fields=Origin: {origin}")));
    if media.hls && media.subtitle_url.is_none() {
        args.push("--demuxer-lavf-format=hls".into());
    }
    if media.is_file {
        args.push("--sub-auto=no".into());
    }
    args.extend(present(&media.audio_url).map(|url| format!("--audio-file={url}")));
    args.extend(present(&media.subtitle_url).map(|url| format!("--sub-file={url}")));
    args.push(format!("--force-media-title={}", media.title));
    if media.start > 0.0 {
        args.push(format!("--start={}", media.start));
    }
    args.into_iter().map(Arg::plain).collect()
}

/// The user's own command: the program, and its arguments with the placeholders filled in.
/// None without a program.
///
/// Each argument stays one argument, whatever the values hold, and what a value holds is never
/// read as a placeholder. The program is taken as it is written: nothing of a stream chooses
/// what runs. An argument that is nothing but a placeholder without a value is left out.
pub fn custom_command_line(template: &[String], media: &Media) -> Option<(PathBuf, Vec<Arg>)> {
    let (program, arguments) = template.split_first()?;
    let values = [
        ("{url}", media.url.as_str()),
        ("{referer}", media.referer.as_deref().unwrap_or_default()),
        ("{origin}", media.origin.as_deref().unwrap_or_default()),
        ("{audio}", media.audio_url.as_deref().unwrap_or_default()),
        (
            "{subtitle}",
            media.subtitle_url.as_deref().unwrap_or_default(),
        ),
        ("{title}", media.show.as_str()),
        ("{episode}", media.episode.as_str()),
    ];
    let filled = arguments.iter().filter_map(|argument| {
        let is_empty = values
            .iter()
            .any(|(name, value)| argument == name && value.is_empty());
        (!is_empty).then(|| Arg::plain(filled(argument, &values)))
    });
    Some((PathBuf::from(program), filled.collect()))
}

/// Reads the text once, from left to right.
fn filled(text: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        filled.push_str(&rest[..at]);
        rest = &rest[at..];
        let placeholder = values.iter().find(|(name, _)| rest.starts_with(name));
        if let Some((name, value)) = placeholder {
            filled.push_str(value);
            rest = &rest[name.len()..];
        } else {
            filled.push('{');
            rest = &rest[1..];
        }
    }
    filled.push_str(rest);
    filled
}

fn present(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|value| !value.is_empty())
}
