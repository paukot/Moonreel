// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a video is a whole episode, as far as can be told without playing it
//! (docs/06-downloads.md, Finish).

use std::path::{Path, PathBuf};
use std::time::Duration;

use moonreel_storage::Incomplete;
use moonreel_tools::process::{Arg, Process, ProcessError};
use serde::Deserialize;
use tokio::fs;
use tokio_util::sync::CancellationToken;

use super::{End, Worker};
use crate::DownloadError;

const LEAST_BYTES: u64 = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(20);
const OUTPUT: usize = 1024 * 1024;

/// How long the episode should be, in seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Lengths {
    /// Of this very episode.
    pub exact: Option<f64>,
    /// Of the episodes of the show. The first one may be twice as long, and a special short.
    pub usual: Option<f64>,
}

impl Lengths {
    /// What `found` falls short of. Longer is never wrong.
    fn missed_by(self, found_s: f64) -> Option<Incomplete> {
        let misses = |expected: Option<f64>, share: f64| {
            let expected_s = expected.filter(|expected| found_s < expected * share)?;
            Some(Incomplete {
                found_s,
                expected_s,
            })
        };
        if self.exact.is_some() {
            misses(self.exact, 0.9)
        } else {
            misses(self.usual, 0.5)
        }
    }
}

/// What was learned about a video that is good.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Checked {
    /// Shorter than the episode should be. Everything else is right.
    pub missed_by: Option<Incomplete>,
    pub has_subtitles: bool,
}

#[derive(Deserialize)]
struct Report {
    #[serde(default)]
    streams: Vec<Stream>,
    format: Format,
}

#[derive(Deserialize)]
struct Stream {
    codec_type: Option<String>,
}

#[derive(Deserialize)]
struct Format {
    format_name: String,
    /// Seconds, as text.
    duration: Option<String>,
}

impl Worker {
    /// Without ffprobe only the size is looked at. `file` may be a name in `folder`.
    pub(super) async fn check(
        &self,
        folder: &Path,
        file: &Path,
        lengths: Lengths,
        stop: &CancellationToken,
    ) -> Result<Checked, End> {
        let invalid = |why: &'static str| {
            tracing::warn!(why, "a finished video is no good");
            End::Failed(DownloadError::OutputInvalid(None))
        };
        let size = fs::metadata(folder.join(file))
            .await
            .map(|found| found.len());
        if size.unwrap_or_default() <= LEAST_BYTES {
            return Err(invalid("too small"));
        }
        let Some(ffprobe) = self.ffprobe().await else {
            return Ok(Checked::default());
        };
        let about = [
            "-show_entries",
            "format=format_name,duration:stream=codec_type",
        ];
        let Some(output) = self.probe(&ffprobe, folder, file, &about, stop).await? else {
            return Ok(Checked::default());
        };
        let Ok(Report { streams, format }) = serde_json::from_slice(&output) else {
            return Err(invalid("not readable"));
        };
        let has = |kind: &str| {
            let mut kinds = streams.iter().filter_map(|one| one.codec_type.as_deref());
            kinds.any(|one| one == kind)
        };
        if !format.format_name.split(',').any(|name| name == "mp4") {
            return Err(invalid("no MP4 file"));
        }
        if !has("video") || !has("audio") {
            return Err(invalid("no picture or no sound"));
        }
        let found_s = format.duration.and_then(|text| text.parse::<f64>().ok());
        let found_s = found_s.filter(|seconds| seconds.is_finite() && *seconds > 0.0);
        let found_s = found_s.ok_or_else(|| invalid("no length"))?;

        // What the head of a file says about its length stays when its end is cut off.
        let end = format!("{:.3}%+5", found_s * 0.9);
        let at_the_end = [
            "-read_intervals",
            &end,
            "-select_streams",
            "v",
            "-show_entries",
            "packet=pts_time",
        ];
        let output = self
            .probe(&ffprobe, folder, file, &at_the_end, stop)
            .await?;
        if output.is_some_and(|text| !String::from_utf8_lossy(&text).contains("pts_time")) {
            return Err(invalid("cut off"));
        }
        Ok(Checked {
            missed_by: lengths.missed_by(found_s),
            has_subtitles: has("subtitle"),
        })
    }

    /// It comes with ffmpeg, in the same folder.
    async fn ffprobe(&self) -> Option<PathBuf> {
        let ffmpeg = self.find(moonreel_tools::discovery::Tool::Ffmpeg).await?;
        let real = fs::canonicalize(&ffmpeg).await.ok();
        for ffmpeg in std::iter::once(ffmpeg).chain(real) {
            let mut ffprobe = ffmpeg.with_file_name("ffprobe");
            if let Some(ending) = ffmpeg.extension() {
                ffprobe.set_extension(ending);
            }
            if fs::metadata(&ffprobe)
                .await
                .is_ok_and(|found| found.is_file())
            {
                return Some(ffprobe);
            }
        }
        None
    }

    /// What ffprobe says as JSON, nothing when it cannot read the file, and None when nobody
    /// could be asked.
    async fn probe(
        &self,
        ffprobe: &Path,
        folder: &Path,
        file: &Path,
        about: &[&str],
        stop: &CancellationToken,
    ) -> Result<Option<Vec<u8>>, End> {
        let mut args: Vec<Arg> = ["-v", "error", "-of", "json"].map(Arg::plain).into();
        args.extend(about.iter().map(|arg| Arg::plain(*arg)));
        args.push(Arg::plain("-i"));
        // The name holds the title, and could be read as the name of a protocol.
        let mut name = std::ffi::OsString::from("file:");
        name.push(file);
        args.push(match name.into_string() {
            Ok(name) => Arg::Title(name),
            Err(name) => Arg::plain(name),
        });
        let process = Process {
            program: ffprobe.to_owned(),
            args,
            env: self.parts.env.for_files(),
            folder: folder.to_owned(),
            timeout: TIMEOUT,
            output_limit: OUTPUT,
        };
        match self.parts.processes.run(process, stop).await {
            Ok(output) if output.code == Some(0) => Ok(Some(output.stdout)),
            Ok(_) => Ok(Some(Vec::new())),
            Err(_) if stop.is_cancelled() => Err(End::Stopped),
            Err(error) => {
                if !matches!(error, ProcessError::Start { .. }) {
                    tracing::warn!(%error, "ffprobe did not say what is in a file");
                }
                Ok(None)
            }
        }
    }
}
