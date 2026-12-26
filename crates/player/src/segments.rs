// SPDX-License-Identifier: GPL-3.0-or-later

//! Which parts of a file can be skipped (docs/05-player.md, Skip segments). The times come from
//! elsewhere and may be of another cut of the episode.

use moonreel_storage::settings::Settings;
use moonreel_storage::{SegmentKind, StoredSegment};
use serde::Serialize;
use ts_rs::TS;

/// A part of the file that plays. In seconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SkipSegment {
    pub kind: SegmentKind,
    pub start: f64,
    pub end: f64,
}

/// Shorter than this is not worth a button.
const SHORTEST: f64 = 5.0;
/// Times taken from a file whose length differs by less are of the same cut.
const SAME_CUT: f64 = 5.0;
/// From this difference on they belong to another cut, which shifting does not fit.
const ANOTHER_CUT: f64 = 30.0;
/// So many seconds before its end a segment is not offered any more.
const TOO_LATE: f64 = 1.0;
/// An outro that ends this close to the end of the file takes the rest of it along.
const REACHES_THE_END: f64 = 5.0;
/// An outro that begins after this many tenths of the file says that the episode was watched.
const LATE: f64 = 7.0;

/// What of the known times fits this file, in its order. Nothing without the file's length:
/// whether they are of this cut cannot be told then.
pub fn usable(known: &[StoredSegment], duration: Option<f64>) -> Vec<SkipSegment> {
    let Some(duration) = measured(duration) else {
        return Vec::new();
    };
    let mut fitting: Vec<_> = known
        .iter()
        .filter_map(|segment| fit(segment, duration))
        .collect();
    fitting.sort_by(|one, other| one.start.total_cmp(&other.start));
    fitting
}

/// A live or broken stream reports a length of zero.
fn measured(duration: Option<f64>) -> Option<f64> {
    duration.filter(|duration| duration.is_finite() && *duration > 0.0)
}

fn fit(segment: &StoredSegment, duration: f64) -> Option<SkipSegment> {
    // A length of zero is one that nobody measured.
    let difference = measured(Some(segment.episode_length)).map_or(0.0, |of| duration - of);
    let shift = if difference.abs() <= SAME_CUT {
        0.0
    } else if difference.abs() < ANOTHER_CUT {
        difference
    } else {
        return None;
    };
    let start = (segment.start + shift).max(0.0);
    let end = (segment.end + shift).min(duration);
    // One that starts beyond the file is left with no length at all.
    (end - start >= SHORTEST).then_some(SkipSegment {
        kind: segment.kind,
        start,
        end,
    })
}

/// The segments that `position` is in, while there is still something of them to skip. They may
/// overlap; the order is that of their starts.
pub fn holding(segments: &[SkipSegment], position: f64) -> impl Iterator<Item = SkipSegment> {
    segments
        .iter()
        .copied()
        .filter(move |segment| position >= segment.start && position < segment.end - TOO_LATE)
}

/// The one of them that is offered.
pub fn offered(segments: &[SkipSegment], position: f64) -> Option<SkipSegment> {
    holding(segments, position).next()
}

fn is_outro(kind: SegmentKind) -> bool {
    matches!(kind, SegmentKind::Ed | SegmentKind::MixedEd)
}

/// Whether skipping it is the end of the file.
pub fn ends_the_file(segment: SkipSegment, duration: Option<f64>) -> bool {
    is_outro(segment.kind)
        && measured(duration).is_some_and(|duration| segment.end >= duration - REACHES_THE_END)
}

/// Whether `position` has reached an outro that is late enough to mean that the episode was
/// watched.
pub fn in_late_outro(segments: &[SkipSegment], position: f64, duration: Option<f64>) -> bool {
    measured(duration).is_some_and(|duration| {
        segments.iter().any(|segment| {
            is_outro(segment.kind)
                && segment.start * 10.0 > duration * LATE
                && position >= segment.start
        })
    })
}

/// Whether the settings have it skipped without being asked.
pub fn is_skipped_by_itself(kind: SegmentKind, settings: &Settings) -> bool {
    let wanted = BySort {
        intro: settings.auto_skip_intro,
        outro: settings.auto_skip_outro,
        recap: settings.auto_skip_recap,
    };
    *wanted.of(kind)
}

/// One of something for each of the sorts of segment that a user tells apart.
#[derive(Debug, Clone, Default)]
pub struct BySort<T> {
    pub intro: T,
    pub outro: T,
    pub recap: T,
}

impl<T> BySort<T> {
    pub fn of(&self, kind: SegmentKind) -> &T {
        match kind {
            SegmentKind::Op | SegmentKind::MixedOp => &self.intro,
            SegmentKind::Ed | SegmentKind::MixedEd => &self.outro,
            SegmentKind::Recap => &self.recap,
        }
    }
}
