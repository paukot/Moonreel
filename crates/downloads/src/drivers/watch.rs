// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs a tool, ends it when it makes no progress, and finds out what went wrong. Its output
//! holds the address of the stream, so nothing of it is logged or kept.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use moonreel_tools::process::{Ended, ProcessError, Processes, Program};
use tokio::sync::watch::channel;
use tokio::time::sleep;
use tokio_util::sync::CancellationToken;

use std::fs::File;

const STALLED: Duration = Duration::from_secs(120);

/// What the output says about a failure, the most telling one last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Cause {
    Http(u16),
    /// yt-dlp got nothing to put behind the parts that were there.
    NoData,
    /// ffmpeg left out a segment, and would end as if nothing were wrong.
    SegmentMissing,
    /// yt-dlp wants to hand the stream to ffmpeg.
    NeedsFfmpeg,
    PermissionDenied,
    DiskFull,
}

impl Cause {
    pub fn of(line: &str) -> Option<Self> {
        let has = |text: &str| line.contains(text);
        if has("No space left on device") || has("[Errno 28]") || has("Disk quota exceeded") {
            Some(Self::DiskFull)
        } else if has("Permission denied") || has("[Errno 13]") || has("Read-only file system") {
            Some(Self::PermissionDenied)
        } else if has("will be delegated to") {
            Some(Self::NeedsFfmpeg)
        } else if has("failed too many times, skipping") {
            Some(Self::SegmentMissing)
        } else if has("Did not get any data blocks") {
            Some(Self::NoData)
        } else {
            http_status(line).map(Self::Http)
        }
    }

    /// ffmpeg ends with 256 less the number of the system's error.
    pub fn of_ffmpeg(exit_code: i32) -> Option<Self> {
        match 256 - exit_code {
            13 => Some(Self::PermissionDenied),
            28 => Some(Self::DiskFull),
            _ => None,
        }
    }

    pub fn text(cause: Option<Self>) -> String {
        match cause {
            Some(Self::Http(status)) => format!("the server answered {status}"),
            Some(Self::NoData) => "the parts do not fit the stream".into(),
            Some(Self::SegmentMissing) => "a part of the episode is missing".into(),
            Some(Self::NeedsFfmpeg) => "the stream needs ffmpeg".into(),
            Some(Self::PermissionDenied) => "a file could not be written".into(),
            Some(Self::DiskFull) => "no space left".into(),
            None => "the cause is not known".into(),
        }
    }
}

/// yt-dlp writes "HTTP Error 403", ffmpeg "HTTP error 403" and "Server returned 403".
fn http_status(line: &str) -> Option<u16> {
    let rest = ["HTTP Error ", "HTTP error ", "Server returned "]
        .iter()
        .find_map(|start| Some(line.split_once(start)?.1))?;
    rest.get(..3)?.parse().ok()
}

/// What a line of output means for the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seen {
    Nothing,
    /// The tool gets on.
    Progress,
    /// There is no use in letting it go on.
    Enough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Watched {
    pub ended: Ended,
    pub stalled: bool,
    pub cause: Option<Cause>,
}

impl Watched {
    /// ffmpeg says 0 as well when it left something out.
    pub fn is_success(&self) -> bool {
        self.ended.code == Some(0) && self.cause != Some(Cause::SegmentMissing)
    }
}

/// Returns when nothing of the program is left. `lock` becomes its standard input.
pub(crate) async fn watch(
    processes: &Processes,
    program: Program,
    lock: File,
    stop: &CancellationToken,
    mut on_line: impl FnMut(&str) -> Seen + Send + 'static,
) -> Result<Watched, ProcessError> {
    let stop = stop.child_token();
    let (alive, mut signs) = channel(());
    let found = Arc::new(Mutex::new(None));

    let (enough, causes) = (stop.clone(), found.clone());
    let on_line = move |line: &str| {
        let cause = Cause::of(line);
        let mut found = causes.lock().unwrap_or_else(PoisonError::into_inner);
        *found = (*found).max(cause);
        drop(found);
        let seen = on_line(line);
        if seen == Seen::Enough || cause == Some(Cause::SegmentMissing) {
            enough.cancel();
        }
        if seen == Seen::Progress {
            alive.send_replace(());
        }
    };

    let mut run = std::pin::pin!(processes.follow(program, Some(lock), on_line, &stop));
    let mut stalled = false;
    let ended = loop {
        tokio::select! {
            ended = &mut run => break ended?,
            Ok(()) = signs.changed() => {}
            () = sleep(STALLED), if !stalled => {
                stalled = true;
                stop.cancel();
            }
        }
    };
    let cause = *found.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(Watched {
        ended,
        stalled,
        cause,
    })
}
