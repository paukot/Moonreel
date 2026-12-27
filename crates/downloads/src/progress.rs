// SPDX-License-Identifier: GPL-3.0-or-later

//! What the two tools print about their progress. None of it is trusted: numbers are missing,
//! shrink or make no sense, and other output comes between.

use std::time::Duration;

use tokio::time::Instant;

/// So often at most is progress passed on. The queue tells the page less often still.
const BETWEEN_REPORTS: Duration = Duration::from_millis(250);

/// What starts a line of yt-dlp that holds its progress.
pub const MARK: &str = "MRDL|";

/// The template that makes such lines. Its fields are those of [`parse_ytdlp`].
pub const TEMPLATE: &str = "download:MRDL|%(progress.status)s|%(progress.downloaded_bytes)s\
    |%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s\
    |%(progress.eta)s|%(progress.fragment_index)s|%(progress.fragment_count)s";

/// How far a job is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    pub received: u64,
    pub total: Option<u64>,
    pub fragments_done: Option<u32>,
    pub fragments_total: Option<u32>,
    pub speed_bps: Option<u64>,
    pub eta_seconds: Option<u64>,
    /// 0 to 1. None when nothing says how much there is.
    pub fraction: Option<f64>,
}

/// One report of a tool.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    pub received: Option<u64>,
    /// As the server says it.
    pub total: Option<u64>,
    pub estimate: Option<u64>,
    pub fragments_done: Option<u32>,
    pub fragments_total: Option<u32>,
    pub speed_bps: Option<u64>,
    pub eta_seconds: Option<u64>,
    /// How much of the episode is there, in seconds of it.
    pub seconds: Option<f64>,
    /// How many seconds of the episode come in one second.
    pub pace: Option<f64>,
}

/// `NA`, an empty field and nonsense are all the same: not known.
fn number(field: Option<&str>) -> Option<f64> {
    let value: f64 = field?.trim().parse().ok()?;
    (value.is_finite() && value >= 0.0).then_some(value)
}

fn whole(field: Option<&str>) -> Option<u64> {
    // Too large a number becomes the largest there is.
    number(field).map(|value| value as u64)
}

fn count(field: Option<&str>) -> Option<u32> {
    whole(field).and_then(|value| u32::try_from(value).ok())
}

/// None for a line that is no progress.
pub fn parse_ytdlp(line: &str) -> Option<Reading> {
    let mut fields = line.trim_start().strip_prefix(MARK)?.split('|');
    let _status = fields.next();
    Some(Reading {
        received: whole(fields.next()),
        total: whole(fields.next()),
        estimate: whole(fields.next()),
        speed_bps: whole(fields.next()),
        eta_seconds: whole(fields.next()),
        fragments_done: count(fields.next()),
        fragments_total: count(fields.next()).filter(|total| *total > 0),
        ..Reading::default()
    })
}

/// The number of fragments, from the line that yt-dlp writes before it looks at the parts that are
/// there. When there are none left to fetch, no line of progress names it.
pub fn fragments_named(line: &str) -> Option<u32> {
    let (start, rest) = line.split_once("] Total fragments: ")?;
    let total = rest.split(' ').next()?.trim().parse().ok()?;
    (start.starts_with('[') && total > 0).then_some(total)
}

/// Collects the `key=value` lines of ffmpeg's `-progress` into blocks.
#[derive(Debug, Default)]
pub struct FfmpegBlocks(Reading);

impl FfmpegBlocks {
    /// Gives a block with its last line. That line says `end` also when ffmpeg was stopped, so
    /// it proves nothing: only the exit code does.
    pub fn take(&mut self, line: &str) -> Option<Reading> {
        let (key, value) = line.split_once('=')?;
        let value = Some(value.trim());
        match key.trim() {
            "total_size" => self.0.received = whole(value),
            "out_time_us" => self.0.seconds = number(value).map(|time| time / 1e6),
            "speed" => self.0.pace = number(value.map(|text| text.trim_end_matches('x').trim())),
            "progress" => return Some(std::mem::take(&mut self.0)),
            _ => {}
        }
        None
    }
}

/// Makes one steady progress out of the reports of a run.
#[derive(Debug, Default)]
pub struct Meter {
    /// The length of the episode in seconds, where it is known.
    expected: Option<f64>,
    now: Progress,
    seconds: f64,
    reported: Option<Instant>,
    /// For the speed of a tool that does not tell it.
    measured: Option<(Instant, u64)>,
}

/// What a report changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// There is more than before, so the tool is alive.
    pub moved: bool,
    /// To be passed on, unless something was just now.
    pub report: Option<Progress>,
}

impl Meter {
    pub fn new(expected: Option<f64>) -> Self {
        Self {
            expected: expected.filter(|seconds| seconds.is_finite() && *seconds > 0.0),
            ..Self::default()
        }
    }

    pub fn take(&mut self, reading: &Reading) -> Step {
        let now = &mut self.now;
        let received = reading.received.unwrap_or_default();
        let seconds = reading.seconds.unwrap_or_default();
        let moved = received > now.received
            || seconds > self.seconds
            || reading.fragments_done > now.fragments_done;

        // What is there does not become less. The tools count what they have begun, and begin it
        // again.
        now.received = now.received.max(received);
        self.seconds = self.seconds.max(seconds);
        now.fragments_total = reading.fragments_total.or(now.fragments_total);
        now.fragments_done = now.fragments_done.max(reading.fragments_done);
        if let (Some(done), Some(total)) = (now.fragments_done, now.fragments_total) {
            now.fragments_done = Some(done.min(total));
        }
        let total = reading.total.or(reading.estimate);
        now.total = total.or(now.total).map(|total| total.max(now.received));

        let at = Instant::now();
        now.speed_bps = reading.speed_bps.or_else(|| {
            let (before, had) = self.measured?;
            let took = at.duration_since(before).as_secs_f64();
            // As fast as the block came, but never by a division by nothing.
            (took > 0.0).then(|| ((now.received - had) as f64 / took) as u64)
        });
        self.measured = Some((at, now.received));
        let left = self
            .expected
            .map(|expected| (expected - self.seconds).max(0.0));
        now.eta_seconds = reading.eta_seconds.or_else(|| {
            let pace = reading.pace.filter(|pace| *pace > 0.0)?;
            Some((left? / pace) as u64)
        });
        let share = part(
            now.fragments_done.map(f64::from),
            now.fragments_total.map(f64::from),
        )
        .or_else(|| {
            part(
                Some(now.received as f64),
                now.total.map(|total| total as f64),
            )
        })
        .or_else(|| part(Some(self.seconds), self.expected));
        if let Some(share) = share {
            now.fraction = Some(now.fraction.unwrap_or_default().max(share));
        }

        let is_due = self
            .reported
            .is_none_or(|before| at.duration_since(before) >= BETWEEN_REPORTS);
        if is_due {
            self.reported = Some(at);
        }
        Step {
            moved,
            report: is_due.then(|| self.now.clone()),
        }
    }
}

pub(crate) fn part(done: Option<f64>, total: Option<f64>) -> Option<f64> {
    let total = total.filter(|total| *total > 0.0)?;
    Some((done? / total).clamp(0.0, 1.0))
}
