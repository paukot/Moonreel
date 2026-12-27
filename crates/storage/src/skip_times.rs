// SPDX-License-Identifier: GPL-3.0-or-later

//! The cache of what AniSkip answered (docs/07-data-and-storage.md).

use moonreel_common::ids::{EpisodeNumber, MalId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Database, StorageError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum SegmentKind {
    Op,
    Ed,
    Recap,
    MixedOp,
    MixedEd,
}

/// Times in seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredSegment {
    pub kind: SegmentKind,
    pub start: f64,
    pub end: f64,
    /// The length of the file the times were taken from.
    pub episode_length: f64,
}

impl Database {
    /// The stored answer and when it was fetched. An empty list is an answer too: there are
    /// none. How long either counts is the caller's to say.
    pub async fn skip_times(
        &self,
        id: MalId,
        episode: &EpisodeNumber,
    ) -> Result<Option<(Vec<StoredSegment>, i64)>, StorageError> {
        let row: Option<(String, i64)> = sqlx::query_as(
            "SELECT segments, fetched_at FROM skip_times WHERE mal_id = ? AND episode = ?",
        )
        .bind(id.0)
        .bind(&episode.0)
        .fetch_optional(self.reader())
        .await?;
        // An answer that cannot be read is asked for again.
        Ok(row.and_then(|(text, at)| Some((serde_json::from_str(&text).ok()?, at))))
    }

    /// Every answer, to be asked for again when an episode is next played.
    pub async fn delete_skip_times(&self) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM skip_times")
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    pub async fn put_skip_times(
        &self,
        id: MalId,
        episode: &EpisodeNumber,
        segments: &[StoredSegment],
        now: i64,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO skip_times (mal_id, episode, segments, fetched_at) VALUES (?, ?, ?, ?)
             ON CONFLICT (mal_id, episode) DO UPDATE SET
               segments = excluded.segments, fetched_at = excluded.fetched_at",
        )
        .bind(id.0)
        .bind(&episode.0)
        .bind(serde_json::json!(segments).to_string())
        .bind(now)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }
}
