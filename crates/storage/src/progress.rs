// SPDX-License-Identifier: GPL-3.0-or-later

//! What the user has watched: `watch_progress` and `history_events`
//! (docs/07-data-and-storage.md).

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, SqliteConnection};
use ts_rs::TS;

use crate::sources::{mode_name, mode_named};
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
    /// None when nobody knows it.
    pub mode: Option<Mode>,
}

/// Where a page of the history ends: the next one begins after it. A row that arrives or
/// goes moves no other one from one page to the next, also where many share one time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HistoryCursor {
    pub started_at: i64,
    pub id: i64,
}

/// A sitting as the History screen lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryRow {
    pub id: i64,
    pub anilist_id: AnilistId,
    pub episode: EpisodeNumber,
    pub started_at: i64,
    pub seconds_watched: f64,
    pub backend: String,
    /// The version of this sitting. One stored before that was kept has the version the episode
    /// was last played in, and none when nothing says.
    pub mode: Option<Mode>,
}

impl HistoryRow {
    pub fn cursor(&self) -> HistoryCursor {
        HistoryCursor {
            started_at: self.started_at,
            id: self.id,
        }
    }
}

/// What the user wants to be forgotten. None of it touches the watchlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryScope {
    /// The list of sittings only.
    Events,
    /// That list, and every position and watched mark.
    Progress,
    Searches,
    All,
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

    pub async fn add_history_event(&self, event: &HistoryEvent) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO history_events
               (anilist_id, episode, started_at, ended_at, seconds_watched, backend, was_local,
                mode)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(event.anilist_id.0)
        .bind(&event.episode.0)
        .bind(event.started_at)
        .bind(event.ended_at)
        .bind(event.seconds_watched)
        .bind(&event.backend)
        .bind(event.was_local)
        .bind(event.mode.map(|mode| mode_name(Some(mode))))
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// Up to `limit` sittings from `before` on, the newest first.
    pub async fn history_page(
        &self,
        before: Option<HistoryCursor>,
        limit: u32,
    ) -> Result<Vec<HistoryRow>, StorageError> {
        let before = before.unwrap_or(HistoryCursor {
            started_at: i64::MAX,
            id: i64::MAX,
        });
        let rows = sqlx::query(
            "SELECT h.id, h.anilist_id, h.episode, h.started_at, h.seconds_watched, h.backend,
                    coalesce(h.mode, p.mode) AS mode
             FROM history_events AS h
             LEFT JOIN watch_progress AS p
               ON p.anilist_id = h.anilist_id AND p.episode = h.episode
             WHERE (h.started_at, h.id) < (?, ?)
             ORDER BY h.started_at DESC, h.id DESC LIMIT ?",
        )
        .bind(before.started_at)
        .bind(before.id)
        .bind(limit)
        .fetch_all(self.reader())
        .await?;
        rows.iter()
            .map(|row| {
                let mode: Option<String> = row.try_get("mode")?;
                Ok(HistoryRow {
                    id: row.try_get("id")?,
                    anilist_id: AnilistId(row.try_get("anilist_id")?),
                    episode: EpisodeNumber(row.try_get("episode")?),
                    started_at: row.try_get("started_at")?,
                    seconds_watched: row.try_get("seconds_watched")?,
                    backend: row.try_get("backend")?,
                    mode: mode.as_deref().and_then(mode_named),
                })
            })
            .collect()
    }

    /// Takes one sitting out of the history. Its show, or None when it was gone already.
    pub async fn remove_history_event(&self, id: i64) -> Result<Option<AnilistId>, StorageError> {
        let show: Option<u32> =
            sqlx::query_scalar("DELETE FROM history_events WHERE id = ? RETURNING anilist_id")
                .bind(id)
                .fetch_optional(self.writer()?)
                .await?;
        Ok(show.map(AnilistId))
    }

    pub async fn clear_history(&self, scope: HistoryScope) -> Result<(), StorageError> {
        const EVENTS: &str = "DELETE FROM history_events";
        const PROGRESS: &str = "DELETE FROM watch_progress";
        const HIDDEN: &str = "DELETE FROM continue_hidden";
        const SEARCHES: &str = "DELETE FROM recent_searches";
        let statements: &[&'static str] = match scope {
            HistoryScope::Events => &[EVENTS],
            HistoryScope::Progress => &[EVENTS, PROGRESS, HIDDEN],
            HistoryScope::Searches => &[SEARCHES],
            HistoryScope::All => &[EVENTS, PROGRESS, HIDDEN, SEARCHES],
        };
        let mut transaction = self.writer()?.begin().await?;
        for sql in statements {
            sqlx::query(*sql).execute(&mut *transaction).await?;
        }
        transaction.commit().await?;
        Ok(())
    }
}

/// Whether the mark is new. A second time keeps the time of the first. `mode` is None for a
/// mark set by hand.
pub(crate) async fn put_mark(
    connection: &mut SqliteConnection,
    id: AnilistId,
    episode: &EpisodeNumber,
    mode: Option<Mode>,
    now: i64,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO watch_progress
           (anilist_id, episode, episode_sort, watched, watched_at, mode, updated_at)
         VALUES (?, ?, ?, 1, ?, ?, ?)
         ON CONFLICT (anilist_id, episode) DO UPDATE SET
           watched = 1,
           watched_at = excluded.watched_at,
           mode = coalesce(excluded.mode, watch_progress.mode),
           updated_at = excluded.updated_at
         WHERE watch_progress.watched = 0",
    )
    .bind(id.0)
    .bind(&episode.0)
    .bind(episode.sort_value())
    .bind(now)
    .bind(mode.map(|mode| mode_name(Some(mode))))
    .bind(now)
    .execute(connection)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Whether there was a mark.
pub(crate) async fn remove_mark(
    connection: &mut SqliteConnection,
    id: AnilistId,
    episode: &EpisodeNumber,
    now: i64,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE watch_progress
         SET watched = 0, watched_at = NULL, position_s = 0, updated_at = ?
         WHERE anilist_id = ? AND episode = ? AND watched = 1",
    )
    .bind(now)
    .bind(id.0)
    .bind(&episode.0)
    .execute(connection)
    .await?;
    Ok(result.rows_affected() > 0)
}
