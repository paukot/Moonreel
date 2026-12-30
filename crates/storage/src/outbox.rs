// SPDX-License-Identifier: GPL-3.0-or-later

//! What was changed here and has still to reach a tracker, and how far a tracker's list has been
//! read (docs/08-metadata-and-trackers.md, Sync).

use moonreel_common::ids::AnilistId;
use sqlx::FromRow;

use crate::{Database, StorageError, TrackerKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(rename_all = "lowercase")]
pub enum OutboxAction {
    /// The entry on the tracker is brought in step with the one here.
    Push,
    /// The show left the list here, and its entry on the tracker goes too.
    Delete,
}

/// A row of `sync_outbox`.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct OutboxRow {
    #[sqlx(try_from = "u32")]
    pub anilist_id: AnilistId,
    pub action: OutboxAction,
    /// Which change it is. A later one of the same show has a higher number.
    pub version: i64,
    /// None once it was given up.
    pub due_at: Option<i64>,
    /// How often it failed.
    pub attempts: u32,
    /// The code of the last failure.
    pub error: Option<String>,
}

/// How far the list on a tracker has been read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, FromRow)]
pub struct PullState {
    /// The time of the newest change that was read, as the tracker has it.
    pub pulled_through: Option<i64>,
    /// When the whole list was read last.
    pub full_pull_at: Option<i64>,
}

impl Database {
    /// Queues a change of one show. One that waits already is replaced: what is sent is what
    /// stands here when its time has come. Gives the version of the change.
    pub async fn outbox_put(
        &self,
        tracker: TrackerKind,
        id: AnilistId,
        action: OutboxAction,
        due_at: i64,
    ) -> Result<i64, StorageError> {
        Ok(sqlx::query_scalar(
            "INSERT INTO sync_outbox (tracker, anilist_id, action, due_at) VALUES (?, ?, ?, ?)
             ON CONFLICT (tracker, anilist_id) DO UPDATE SET
               action = excluded.action,
               version = sync_outbox.version + 1,
               due_at = excluded.due_at,
               attempts = 0,
               error = NULL
             RETURNING version",
        )
        .bind(tracker.as_str())
        .bind(id.0)
        .bind(action)
        .bind(due_at)
        .fetch_one(self.writer()?)
        .await?)
    }

    /// Everything that waits for one tracker, the first due first and what was given up last.
    pub async fn outbox(&self, tracker: TrackerKind) -> Result<Vec<OutboxRow>, StorageError> {
        Ok(sqlx::query_as(
            "SELECT anilist_id, action, version, due_at, attempts, error FROM sync_outbox
             WHERE tracker = ? ORDER BY due_at IS NULL, due_at, anilist_id",
        )
        .bind(tracker.as_str())
        .fetch_all(self.reader())
        .await?)
    }

    pub async fn outbox_row(
        &self,
        tracker: TrackerKind,
        id: AnilistId,
    ) -> Result<Option<OutboxRow>, StorageError> {
        Ok(sqlx::query_as(
            "SELECT anilist_id, action, version, due_at, attempts, error FROM sync_outbox
             WHERE tracker = ? AND anilist_id = ?",
        )
        .bind(tracker.as_str())
        .bind(id.0)
        .fetch_optional(self.reader())
        .await?)
    }

    /// The change has reached the tracker. A later one of the same show stays.
    pub async fn outbox_done(
        &self,
        tracker: TrackerKind,
        id: AnilistId,
        version: i64,
    ) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM sync_outbox WHERE tracker = ? AND anilist_id = ? AND version = ?")
            .bind(tracker.as_str())
            .bind(id.0)
            .bind(version)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    /// Notes a failure and when to try again, or with None that it is given up. A later change
    /// of the same show starts afresh and is left alone.
    pub async fn outbox_failed(
        &self,
        tracker: TrackerKind,
        id: AnilistId,
        version: i64,
        error: &str,
        due_at: Option<i64>,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE sync_outbox SET attempts = attempts + 1, error = ?, due_at = ?
             WHERE tracker = ? AND anilist_id = ? AND version = ?",
        )
        .bind(error)
        .bind(due_at)
        .bind(tracker.as_str())
        .bind(id.0)
        .bind(version)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// Has everything that failed tried again from the start, also what was given up.
    pub async fn outbox_retry(&self, tracker: TrackerKind, now: i64) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE sync_outbox SET attempts = 0, due_at = ? WHERE tracker = ? AND error IS NOT NULL",
        )
        .bind(now)
        .bind(tracker.as_str())
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    pub async fn pull_state(&self, tracker: TrackerKind) -> Result<PullState, StorageError> {
        let state = sqlx::query_as(
            "SELECT pulled_through, full_pull_at FROM tracker_accounts WHERE tracker = ?",
        )
        .bind(tracker.as_str())
        .fetch_optional(self.reader())
        .await?;
        Ok(state.unwrap_or_default())
    }

    pub async fn set_pull_state(
        &self,
        tracker: TrackerKind,
        state: PullState,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE tracker_accounts SET pulled_through = ?, full_pull_at = ? WHERE tracker = ?",
        )
        .bind(state.pulled_through)
        .bind(state.full_pull_at)
        .bind(tracker.as_str())
        .execute(self.writer()?)
        .await?;
        Ok(())
    }
}
