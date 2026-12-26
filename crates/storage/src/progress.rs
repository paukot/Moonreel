// SPDX-License-Identifier: GPL-3.0-or-later

//! What the user has watched: `watch_progress` and `history_events`
//! (docs/07-data-and-storage.md).

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use sqlx::{FromRow, Row};

use crate::sources::mode_name;
use crate::{Database, StorageError};

/// How far an episode was played.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub seconds: f64,
    /// None while the player has not said it.
    pub duration: Option<f64>,
    pub mode: Mode,
}

/// A row of `watch_progress`.
#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct EpisodeProgress {
    #[sqlx(rename = "position_s")]
    pub seconds: f64,
    #[sqlx(rename = "duration_s")]
    pub duration: Option<f64>,
    pub watched: bool,
    pub watched_at: Option<i64>,
}

/// One sitting in front of one episode.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEvent {
    pub anilist_id: AnilistId,
    pub episode: EpisodeNumber,
    pub started_at: i64,
    pub ended_at: i64,
    /// Time the episode really ran, without pauses.
    pub seconds_watched: f64,
    pub backend: String,
    pub was_local: bool,
}

impl Database {
    pub async fn episode_progress(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
    ) -> Result<Option<EpisodeProgress>, StorageError> {
        Ok(sqlx::query_as(
            "SELECT position_s, duration_s, watched, watched_at FROM watch_progress
             WHERE anilist_id = ? AND episode = ?",
        )
        .bind(id.0)
        .bind(&episode.0)
        .fetch_optional(self.reader())
        .await?)
    }

    /// Every episode of a show that has a row, the one played last first.
    pub async fn show_progress(
        &self,
        id: AnilistId,
    ) -> Result<Vec<(EpisodeNumber, EpisodeProgress)>, StorageError> {
        let rows = sqlx::query(
            "SELECT episode, position_s, duration_s, watched, watched_at FROM watch_progress
             WHERE anilist_id = ? ORDER BY updated_at DESC, episode_sort DESC",
        )
        .bind(id.0)
        .fetch_all(self.reader())
        .await?;
        rows.iter()
            .map(|row| {
                let episode = EpisodeNumber(row.try_get("episode")?);
                Ok((episode, EpisodeProgress::from_row(row)?))
            })
            .collect()
    }

    /// Never touches the watched mark. A length that is not known does not replace one that is.
    pub async fn put_position(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        position: Position,
        now: i64,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO watch_progress
               (anilist_id, episode, episode_sort, position_s, duration_s, mode, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (anilist_id, episode) DO UPDATE SET
               position_s = excluded.position_s,
               duration_s = coalesce(excluded.duration_s, watch_progress.duration_s),
               mode = excluded.mode,
               updated_at = excluded.updated_at",
        )
        .bind(id.0)
        .bind(&episode.0)
        .bind(episode.sort_value())
        .bind(position.seconds)
        .bind(position.duration)
        .bind(mode_name(Some(position.mode)))
        .bind(now)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// Whether the mark is new. A second time keeps the time of the first.
    pub async fn mark_watched(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        mode: Mode,
        now: i64,
    ) -> Result<bool, StorageError> {
        let result = sqlx::query(
            "INSERT INTO watch_progress
               (anilist_id, episode, episode_sort, watched, watched_at, mode, updated_at)
             VALUES (?, ?, ?, 1, ?, ?, ?)
             ON CONFLICT (anilist_id, episode) DO UPDATE SET
               watched = 1,
               watched_at = excluded.watched_at,
               mode = excluded.mode,
               updated_at = excluded.updated_at
             WHERE watch_progress.watched = 0",
        )
        .bind(id.0)
        .bind(&episode.0)
        .bind(episode.sort_value())
        .bind(now)
        .bind(mode_name(Some(mode)))
        .bind(now)
        .execute(self.writer()?)
        .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn add_history_event(&self, event: &HistoryEvent) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO history_events
               (anilist_id, episode, started_at, ended_at, seconds_watched, backend, was_local)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(event.anilist_id.0)
        .bind(&event.episode.0)
        .bind(event.started_at)
        .bind(event.ended_at)
        .bind(event.seconds_watched)
        .bind(&event.backend)
        .bind(event.was_local)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }
}
