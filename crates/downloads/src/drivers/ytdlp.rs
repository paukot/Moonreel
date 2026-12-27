// SPDX-License-Identifier: GPL-3.0-or-later

//! yt-dlp, for a stream that brings its sound with it.

use moonreel_common::ids::StreamLink;
use moonreel_tools::process::Arg;

use crate::parts::VIDEO;
use crate::progress::TEMPLATE;

/// A name that nothing in a job folder has. yt-dlp then does without ffmpeg: under it ffmpeg would
/// report no progress, not say that a segment is missing, and go past some proxies.
const NO_FFMPEG: &str = "no-ffmpeg";

#[derive(Debug, Clone, Copy)]
pub struct Options<'a> {
    pub link: &'a StreamLink,
    pub connections: u8,
    /// For the whole job, in KiB per second. 0 is no limit.
    pub speed_limit: u32,
}

/// To be run in the job folder: yt-dlp replaces variables in a folder that is given with `-P`.
/// The user's own configuration is left out, since one option in there can break a job.
pub fn args(options: &Options) -> Vec<Arg> {
    let link = options.link;
    let mut args = vec![
        Arg::plain("--ignore-config"),
        Arg::plain("--ffmpeg-location"),
        Arg::plain(NO_FFMPEG),
    ];
    for (name, value) in [("Referer", &link.referer), ("Origin", &link.origin)] {
        if let Some(value) = value {
            args.push(Arg::plain("--add-headers"));
            args.push(Arg::Stream(format!("{name}:{value}")));
        }
    }
    let connections = options.connections.max(1).to_string();
    let plain = [
        "--no-skip-unavailable-fragments",
        "--fragment-retries",
        "10",
        "-N",
        &connections,
        // It would not be done again after a stop in the middle of it.
        "--fixup",
        "never",
        "-o",
        VIDEO,
        "--newline",
        "--no-playlist",
        "--progress-template",
        TEMPLATE,
    ];
    args.extend(plain.map(Arg::plain));
    if let Some(rate) = rate(options) {
        args.push(Arg::plain("--limit-rate"));
        args.push(Arg::plain(rate.to_string()));
    }
    // What follows is no option, whatever it looks like.
    args.push(Arg::plain("--"));
    args.push(Arg::Stream(link.url.clone()));
    args
}

/// What yt-dlp says of a stream that it needs ffmpeg for, before the first fragment. The second is
/// one that it can decrypt itself, but so slowly that it would seem to stand still. In lower case,
/// because no version promises the same capitals.
const NEEDS_FFMPEG: [&str; 3] = [
    "will be delegated to",
    "decryption will be performed natively",
    "the formats won't be merged",
];

pub fn needs_ffmpeg(line: &str) -> bool {
    let line = line.to_lowercase();
    NEEDS_FFMPEG.iter().any(|text| line.contains(text))
}

/// Bytes per second for each connection, which is what yt-dlp counts by. A single file has one.
fn rate(options: &Options) -> Option<u64> {
    let connections = if options.link.hls {
        u64::from(options.connections.max(1))
    } else {
        1
    };
    let limit = u64::from(options.speed_limit) * 1024;
    (limit > 0).then(|| (limit / connections).max(1))
}
