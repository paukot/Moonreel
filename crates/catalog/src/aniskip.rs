// SPDX-License-Identifier: GPL-3.0-or-later

//! Intro, outro and recap times from AniSkip (docs/08-metadata-and-trackers.md, AniSkip). It is
//! optional: whatever goes wrong means that there is nothing to skip.

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use moonreel_common::http::{HttpError, StatusCode};
use moonreel_common::ids::{AnilistId, EpisodeNumber, MalId};
use moonreel_common::time::unix_now;
use moonreel_storage::{SegmentKind, StoredSegment};
use serde::Deserialize;

use crate::Catalog;
use crate::connection::Connection;
use crate::results::or_default;
use crate::shows::older_than;

/// Where AniSkip answers.
pub const ENDPOINT: &str = "https://api.aniskip.com";

const TIMEOUT: Duration = Duration::from_secs(5);
const DAY: Duration = Duration::from_secs(24 * 3600);
const KEPT_WHEN_FOUND: Duration = DAY.saturating_mul(30);
const KEPT_WHEN_NONE: Duration = DAY;
/// Times taken from a file whose length is this far off, in seconds, are of another cut.
const SAME_CUT: f64 = 5.0;

#[derive(Debug)]
pub(crate) struct AniSkip {
    connection: Connection,
    endpoint: String,
    /// The cuts, by their length in seconds, that AniSkip has answered about since the stored
    /// times came. It may know none that is closer, and is then not asked at every play.
    cuts: Mutex<HashSet<(MalId, u32, u64)>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    found: bool,
    #[serde(default)]
    results: Vec<Segment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Segment {
    interval: Interval,
    skip_type: String,
    episode_length: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Interval {
    start_time: f64,
    end_time: f64,
}

#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error("there is no connection to use")]
    NoConnection,
    #[error(transparent)]
    Http(#[from] HttpError),
    #[error("HTTP {0}")]
    Status(StatusCode),
    #[error("an answer that was not expected: {0}")]
    Answer(#[from] serde_json::Error),
}

impl Segment {
    fn stored(self) -> Option<StoredSegment> {
        let kind = match self.skip_type.as_str() {
            "op" => SegmentKind::Op,
            "ed" => SegmentKind::Ed,
            "recap" => SegmentKind::Recap,
            "mixed-op" => SegmentKind::MixedOp,
            "mixed-ed" => SegmentKind::MixedEd,
            _ => return None,
        };
        let Interval {
            start_time: start,
            end_time: end,
        } = self.interval;
        (start >= 0.0 && end > start).then_some(StoredSegment {
            kind,
            start,
            end,
            episode_length: self.episode_length,
        })
    }
}

impl AniSkip {
    pub fn new(connection: Connection, endpoint: String) -> Self {
        Self {
            connection,
            endpoint,
            cuts: Mutex::default(),
        }
    }

    /// `length` in whole seconds, 0 for any: then the best segment of each kind comes, whatever
    /// cut it is of.
    async fn ask(
        &self,
        show: MalId,
        episode: u32,
        length: u64,
    ) -> Result<Vec<StoredSegment>, Failure> {
        let client = self.connection.client().ok_or(Failure::NoConnection)?;
        let url = format!(
            "{}/v2/skip-times/{}/{episode}?types=op&types=ed&types=mixed-op&types=mixed-ed\
             &types=recap&episodeLength={length}",
            self.endpoint, show.0
        );
        let request = client.get(&url)?.timeout(TIMEOUT);
        let response = request.send().await.map_err(HttpError::from)?;
        // How it says that it has none.
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }
        if !response.status().is_success() {
            return Err(Failure::Status(response.status()));
        }
        let bytes = response.bytes().await.map_err(HttpError::from)?;
        let answer: Answer = serde_json::from_slice(&bytes)?;
        if !answer.found {
            return Ok(Vec::new());
        }
        let results = answer.results.into_iter();
        Ok(results.filter_map(Segment::stored).collect())
    }

    fn has_answered(&self, show: MalId, episode: u32, length: u64) -> bool {
        self.cuts().contains(&(show, episode, length))
    }

    /// AniSkip has answered about this cut. Times that are stored now replace those of another,
    /// for which it may know better ones than these.
    fn answered(&self, show: MalId, episode: u32, length: u64, stored: bool) {
        let mut cuts = self.cuts();
        if stored {
            cuts.retain(|(of, number, _)| (*of, *number) != (show, episode));
        }
        cuts.insert((show, episode, length));
    }

    fn cuts(&self) -> MutexGuard<'_, HashSet<(MalId, u32, u64)>> {
        self.cuts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// AniSkip counts in whole episodes.
fn whole_number(episode: &EpisodeNumber) -> Option<u32> {
    episode.0.trim().parse().ok().filter(|number| *number > 0)
}

impl Catalog {
    /// How long an episode runs, in seconds, from what AniSkip once said about it. It is not
    /// asked. Of several cuts the shortest counts.
    pub async fn known_length(&self, show: AnilistId, episode: &EpisodeNumber) -> Option<f64> {
        let known = or_default(self.database.show(show).await)?;
        let stored = self.database.skip_times(known.data.mal_id?, episode).await;
        let (segments, _) = or_default(stored)?;
        let lengths = segments.iter().map(|segment| segment.episode_length);
        lengths.filter(|length| *length > 0.0).reduce(f64::min)
    }

    /// What can be skipped in an episode. Empty while `playback.skip_times` is off, when nobody
    /// knows, and when AniSkip cannot be asked. Called once more with the `duration` of the
    /// file, in seconds, it looks for times of that cut where those it has are of another.
    pub async fn skip_segments(
        &self,
        show: AnilistId,
        episode: &EpisodeNumber,
        duration: Option<f64>,
    ) -> Vec<StoredSegment> {
        if !self.settings.current().skip_times {
            return Vec::new();
        }
        let Some(number) = whole_number(episode) else {
            return Vec::new();
        };
        let known = or_default(self.database.show(show).await);
        let Some(show) = known.and_then(|known| known.data.mal_id) else {
            return Vec::new();
        };

        let stored = or_default(self.database.skip_times(show, episode).await);
        let stored = stored.filter(|(segments, at)| {
            let lifetime = if segments.is_empty() {
                KEPT_WHEN_NONE
            } else {
                KEPT_WHEN_FOUND
            };
            !older_than(*at, lifetime, unix_now())
        });
        let segments = match stored {
            Some((segments, _)) => segments,
            None => match self.fetch(show, episode, number, 0).await {
                Some(segments) => segments,
                None => return Vec::new(),
            },
        };

        let Some(duration) = duration.filter(|duration| duration.is_finite() && *duration > 0.0)
        else {
            return segments;
        };
        let is_of_another_cut =
            |segment: &StoredSegment| (segment.episode_length - duration).abs() > SAME_CUT;
        // Not negative and far from the limit of the type: an episode has some thousand seconds.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let length = duration.round() as u64;
        if length > 0
            && segments.iter().any(is_of_another_cut)
            && !self.aniskip.has_answered(show, number, length)
            && let Some(closer) = self.fetch(show, episode, number, length).await
            && !closer.is_empty()
        {
            return closer;
        }
        segments
    }

    /// Asks and keeps the answer. None when there was none, which is not kept: AniSkip may be
    /// back for the next episode. That there are no times for one cut says nothing about others.
    async fn fetch(
        &self,
        show: MalId,
        episode: &EpisodeNumber,
        number: u32,
        length: u64,
    ) -> Option<Vec<StoredSegment>> {
        let segments = match self.aniskip.ask(show, number, length).await {
            Ok(segments) => segments,
            Err(error) => {
                tracing::info!(%error, "AniSkip did not answer");
                return None;
            }
        };
        let stored = length == 0 || !segments.is_empty();
        self.aniskip.answered(show, number, length, stored);
        if stored {
            let kept = self
                .database
                .put_skip_times(show, episode, &segments, unix_now());
            or_default(kept.await);
        }
        Some(segments)
    }
}
