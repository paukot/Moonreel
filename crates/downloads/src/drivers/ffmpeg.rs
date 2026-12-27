// SPDX-License-Identifier: GPL-3.0-or-later

//! ffmpeg, for a stream whose sound comes from another address and where there is no yt-dlp,
//! and for the container of what yt-dlp has downloaded.

use moonreel_common::ids::StreamLink;
use moonreel_tools::process::Arg;

use crate::parts::VIDEO;
use crate::subtitles::Kind;

/// What is being written. It becomes the video once ffmpeg has ended well.
pub(crate) const UNFINISHED: &str = "unfinished.mp4";

/// A warning is the only sign that a segment is missing: the exit code stays 0.
const COMMON: [&str; 7] = [
    "-nostdin",
    "-hide_banner",
    "-loglevel",
    "warning",
    "-progress",
    "pipe:1",
    "-nostats",
];

/// What the help of the demuxer lists when it checks the endings of segment names.
pub const PICKY: &str = "extension_picky";

/// What to ask ffmpeg whether it does.
pub fn probe_args() -> Vec<Arg> {
    ["-hide_banner", "-h", "demuxer=hls"].map(Arg::plain).into()
}

/// To be run in the job folder. `picky` says that this ffmpeg has the option.
pub fn args(link: &StreamLink, picky: bool) -> Vec<Arg> {
    let mut args: Vec<Arg> = COMMON.map(Arg::plain).into();
    for address in std::iter::once(&link.url).chain(&link.audio_url) {
        if link.hls && picky {
            args.extend(["-extension_picky", "0"].map(Arg::plain));
        }
        if let Some(referer) = &link.referer {
            args.push(Arg::plain("-referer"));
            args.push(Arg::Stream(referer.clone()));
        }
        if let Some(origin) = &link.origin {
            args.push(Arg::plain("-headers"));
            args.push(Arg::Stream(format!("Origin: {origin}\r\n")));
        }
        args.push(Arg::plain("-i"));
        args.push(Arg::Stream(address.clone()));
    }
    args.extend(["-c", "copy", "-y", UNFINISHED].map(Arg::plain));
    args
}

/// Puts an MPEG transport stream into the container its name promises.
pub fn remux_args() -> Vec<Arg> {
    let source = format!("file:{VIDEO}");
    let work = [
        "-i",
        &source,
        "-map",
        "0",
        "-dn",
        "-ignore_unknown",
        "-c",
        "copy",
        "-y",
        UNFINISHED,
    ];
    COMMON.into_iter().chain(work).map(Arg::plain).collect()
}

/// Puts the subtitles of the job folder into the video. The kind is said and not guessed: a
/// playlist would make ffmpeg open other files.
pub(crate) fn embed_args(kind: Kind) -> Vec<Arg> {
    let subtitles = kind.file();
    let work = [
        "-i",
        VIDEO,
        "-f",
        kind.format(),
        "-i",
        &subtitles,
        "-map",
        "0",
        "-map",
        "-0:s",
        "-map",
        "1",
        "-dn",
        "-ignore_unknown",
        "-c",
        "copy",
        "-c:s",
        "mov_text",
        "-metadata:s:s:0",
        "language=eng",
        "-y",
        UNFINISHED,
    ];
    COMMON.into_iter().chain(work).map(Arg::plain).collect()
}

/// A transport stream has this byte at the start of each of its packets, 188 bytes long.
pub(crate) fn is_transport_stream(start: &[u8]) -> bool {
    const PACKET: usize = 188;
    const SYNC: u8 = 0x47;
    start.first() == Some(&SYNC) && start.get(PACKET) == Some(&SYNC)
}
