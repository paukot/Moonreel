// SPDX-License-Identifier: GPL-3.0-or-later

//! Storage for optional tracker OAuth accounts, per-show sync links, and conflict queue
//! (docs/08-metadata-and-trackers.md). Access/refresh tokens are never stored in SQLite.

use moonreel_common::ids::AnilistId;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use ts_rs::TS;

use crate::{Database, StorageError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum TrackerKind {
    Anilist,
    Mal,
}

impl TrackerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Anilist => "anilist",
            Self::Mal => "mal",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, StorageError> {
        match raw {
            "anilist" => Ok(Self::Anilist),
            "mal" => Ok(Self::Mal),
            other => Err(StorageError::Database(sqlx::Error::Protocol(format!(
                "unknown tracker: {other}"
            )))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum TrackerAccountStatus {
    Connected,
    NeedsAuth,
    ClientRevoked,
}

impl TrackerAccountStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Connected => "connected",
            Self::NeedsAuth => "needs_auth",
            Self::ClientRevoked => "client_revoked",
        }
    }

    fn parse(raw: &str) -> Result<Self, StorageError> {
        match raw {
            "connected" => Ok(Self::Connected),
            "needs_auth" => Ok(Self::NeedsAuth),
            "client_revoked" => Ok(Self::ClientRevoked),
            other => Err(StorageError::Database(sqlx::Error::Protocol(format!(
                "unknown tracker status: {other}"
            )))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrackerAccount {
    pub tracker: TrackerKind,
    pub username: String,
    pub user_id: String,
    pub client_id: Option<String>,
    pub status: TrackerAccountStatus,
    #[ts(type = "number | null")]
    pub last_synced_at: Option<i64>,
    #[ts(type = "number")]
    pub created_at: i64,
    /// When the sign-in runs out. None when that is not known, or when it renews itself.
    #[ts(type = "number | null")]
    pub signed_in_until: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackerLink {
    pub tracker: TrackerKind,
    pub anilist_id: AnilistId,
    pub remote_media_id: String,
    pub remote_entry_id: Option<String>,
    pub remote_status: String,
    pub remote_progress: u32,
    pub remote_score: Option<u8>,
    pub synced_local_updated_at: i64,
    pub local_removed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum SyncConflictKind {
    Diverged,
    RemoteDeleted,
}

impl SyncConflictKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Diverged => "diverged",
            Self::RemoteDeleted => "remote_deleted",
        }
    }

    fn parse(raw: &str) -> Result<Self, StorageError> {
        match raw {
            "diverged" => Ok(Self::Diverged),
            "remote_deleted" => Ok(Self::RemoteDeleted),
            other => Err(StorageError::Database(sqlx::Error::Protocol(format!(
                "unknown conflict kind: {other}"
            )))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SyncConflictRow {
    #[ts(type = "number")]
    pub id: i64,
    pub tracker: TrackerKind,
    pub anilist_id: AnilistId,
    pub kind: SyncConflictKind,
    pub local_json: String,
    pub remote_json: Option<String>,
    #[ts(type = "number")]
    pub created_at: i64,
}

impl Database {
    pub async fn tracker_accounts_list(&self) -> Result<Vec<TrackerAccount>, StorageError> {
        let rows = sqlx::query(
            "SELECT tracker, username, user_id, client_id, status, last_synced_at, created_at,
                    signed_in_until
             FROM tracker_accounts
             ORDER BY tracker",
        )
        .fetch_all(self.reader())
        .await?;
        rows.into_iter().map(row_to_account).collect()
    }

    pub async fn tracker_account_get(
        &self,
        tracker: TrackerKind,
    ) -> Result<Option<TrackerAccount>, StorageError> {
        let row = sqlx::query(
            "SELECT tracker, username, user_id, client_id, status, last_synced_at, created_at,
                    signed_in_until
             FROM tracker_accounts
             WHERE tracker = ?",
        )
        .bind(tracker.as_str())
        .fetch_optional(self.reader())
        .await?;
        row.map(row_to_account).transpose()
    }

    /// An account that is there already keeps when it was synced.
    pub async fn tracker_account_upsert(
        &self,
        account: &TrackerAccount,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO tracker_accounts
                (tracker, username, user_id, client_id, status, last_synced_at, created_at,
                 signed_in_until)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(tracker) DO UPDATE SET
                username = excluded.username,
                user_id = excluded.user_id,
                client_id = excluded.client_id,
                status = excluded.status,
                last_synced_at = coalesce(excluded.last_synced_at, last_synced_at),
                signed_in_until = excluded.signed_in_until",
        )
        .bind(account.tracker.as_str())
        .bind(&account.username)
        .bind(&account.user_id)
        .bind(&account.client_id)
        .bind(account.status.as_str())
        .bind(account.last_synced_at)
        .bind(account.created_at)
        .bind(account.signed_in_until)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    pub async fn tracker_account_set_status(
        &self,
        tracker: TrackerKind,
        status: TrackerAccountStatus,
    ) -> Result<(), StorageError> {
        sqlx::query("UPDATE tracker_accounts SET status = ? WHERE tracker = ?")
            .bind(status.as_str())
            .bind(tracker.as_str())
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    pub async fn tracker_account_mark_synced(
        &self,
        tracker: TrackerKind,
        synced_at: i64,
    ) -> Result<(), StorageError> {
        sqlx::query("UPDATE tracker_accounts SET last_synced_at = ?, status = 'connected' WHERE tracker = ?")
            .bind(synced_at)
            .bind(tracker.as_str())
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    pub async fn tracker_account_delete(&self, tracker: TrackerKind) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        for sql in [
            "DELETE FROM sync_outbox WHERE tracker = ?",
            "DELETE FROM sync_conflicts WHERE tracker = ?",
            "DELETE FROM tracker_links WHERE tracker = ?",
            "DELETE FROM tracker_accounts WHERE tracker = ?",
        ] {
            sqlx::query(sql)
                .bind(tracker.as_str())
                .execute(&mut *transaction)
                .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    pub async fn tracker_links_list(
        &self,
        tracker: TrackerKind,
    ) -> Result<Vec<TrackerLink>, StorageError> {
        let rows = sqlx::query(
            "SELECT tracker, anilist_id, remote_media_id, remote_entry_id,
                    remote_status, remote_progress, remote_score,
                    synced_local_updated_at, local_removed
             FROM tracker_links
             WHERE tracker = ?",
        )
        .bind(tracker.as_str())
        .fetch_all(self.reader())
        .await?;
        rows.into_iter().map(row_to_link).collect()
    }

    pub async fn tracker_link(
        &self,
        tracker: TrackerKind,
        anilist_id: AnilistId,
    ) -> Result<Option<TrackerLink>, StorageError> {
        let row = sqlx::query(
            "SELECT tracker, anilist_id, remote_media_id, remote_entry_id,
                    remote_status, remote_progress, remote_score,
                    synced_local_updated_at, local_removed
             FROM tracker_links
             WHERE tracker = ? AND anilist_id = ?",
        )
        .bind(tracker.as_str())
        .bind(anilist_id.0)
        .fetch_optional(self.reader())
        .await?;
        row.map(row_to_link).transpose()
    }

    pub async fn tracker_link_upsert(&self, link: &TrackerLink) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO tracker_links
                (tracker, anilist_id, remote_media_id, remote_entry_id,
                 remote_status, remote_progress, remote_score,
                 synced_local_updated_at, local_removed)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(tracker, anilist_id) DO UPDATE SET
                remote_media_id = excluded.remote_media_id,
                remote_entry_id = excluded.remote_entry_id,
                remote_status = excluded.remote_status,
                remote_progress = excluded.remote_progress,
                remote_score = excluded.remote_score,
                synced_local_updated_at = excluded.synced_local_updated_at,
                local_removed = excluded.local_removed",
        )
        .bind(link.tracker.as_str())
        .bind(i64::from(link.anilist_id.0))
        .bind(&link.remote_media_id)
        .bind(&link.remote_entry_id)
        .bind(&link.remote_status)
        .bind(i64::from(link.remote_progress))
        .bind(link.remote_score.map(i64::from))
        .bind(link.synced_local_updated_at)
        .bind(i64::from(u8::from(link.local_removed)))
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    pub async fn tracker_link_delete(
        &self,
        tracker: TrackerKind,
        anilist_id: AnilistId,
    ) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM tracker_links WHERE tracker = ? AND anilist_id = ?")
            .bind(tracker.as_str())
            .bind(i64::from(anilist_id.0))
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    pub async fn sync_conflicts_list(&self) -> Result<Vec<SyncConflictRow>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, tracker, anilist_id, kind, local_json, remote_json, created_at
             FROM sync_conflicts
             ORDER BY created_at DESC, id DESC",
        )
        .fetch_all(self.reader())
        .await?;
        rows.into_iter().map(row_to_conflict).collect()
    }

    /// Whether it is a new one. One that is there already takes what the two sides are now.
    pub async fn sync_conflict_upsert(
        &self,
        tracker: TrackerKind,
        anilist_id: AnilistId,
        kind: SyncConflictKind,
        local_json: &str,
        remote_json: Option<&str>,
        created_at: i64,
    ) -> Result<bool, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let known: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM sync_conflicts WHERE tracker = ? AND anilist_id = ?)",
        )
        .bind(tracker.as_str())
        .bind(anilist_id.0)
        .fetch_one(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO sync_conflicts
                (tracker, anilist_id, kind, local_json, remote_json, created_at)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(tracker, anilist_id) DO UPDATE SET
                kind = excluded.kind,
                local_json = excluded.local_json,
                remote_json = excluded.remote_json,
                created_at = excluded.created_at",
        )
        .bind(tracker.as_str())
        .bind(i64::from(anilist_id.0))
        .bind(kind.as_str())
        .bind(local_json)
        .bind(remote_json)
        .bind(created_at)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(!known)
    }

    /// The two sides of a show agree again.
    pub async fn sync_conflict_settled(
        &self,
        tracker: TrackerKind,
        anilist_id: AnilistId,
    ) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM sync_conflicts WHERE tracker = ? AND anilist_id = ?")
            .bind(tracker.as_str())
            .bind(anilist_id.0)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    pub async fn sync_conflict_delete(&self, id: i64) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM sync_conflicts WHERE id = ?")
            .bind(id)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }
}

fn row_to_account(row: sqlx::sqlite::SqliteRow) -> Result<TrackerAccount, StorageError> {
    Ok(TrackerAccount {
        tracker: TrackerKind::parse(&row.try_get::<String, _>("tracker")?)?,
        username: row.try_get("username")?,
        user_id: row.try_get("user_id")?,
        client_id: row.try_get("client_id")?,
        status: TrackerAccountStatus::parse(&row.try_get::<String, _>("status")?)?,
        last_synced_at: row.try_get("last_synced_at")?,
        created_at: row.try_get("created_at")?,
        signed_in_until: row.try_get("signed_in_until")?,
    })
}

fn row_to_link(row: sqlx::sqlite::SqliteRow) -> Result<TrackerLink, StorageError> {
    let anilist_raw: i64 = row.try_get("anilist_id")?;
    let progress_raw: i64 = row.try_get("remote_progress")?;
    let score_raw: Option<i64> = row.try_get("remote_score")?;
    let local_removed_raw: i64 = row.try_get("local_removed")?;
    Ok(TrackerLink {
        tracker: TrackerKind::parse(&row.try_get::<String, _>("tracker")?)?,
        anilist_id: AnilistId(u32::try_from(anilist_raw).unwrap_or(0)),
        remote_media_id: row.try_get("remote_media_id")?,
        remote_entry_id: row.try_get("remote_entry_id")?,
        remote_status: row.try_get("remote_status")?,
        remote_progress: progress_raw.try_into().unwrap_or(0),
        remote_score: score_raw.and_then(|v| u8::try_from(v).ok()),
        synced_local_updated_at: row.try_get("synced_local_updated_at")?,
        local_removed: local_removed_raw != 0,
    })
}

fn row_to_conflict(row: sqlx::sqlite::SqliteRow) -> Result<SyncConflictRow, StorageError> {
    let anilist_raw: i64 = row.try_get("anilist_id")?;
    Ok(SyncConflictRow {
        id: row.try_get("id")?,
        tracker: TrackerKind::parse(&row.try_get::<String, _>("tracker")?)?,
        anilist_id: AnilistId(u32::try_from(anilist_raw).unwrap_or(0)),
        kind: SyncConflictKind::parse(&row.try_get::<String, _>("kind")?)?,
        local_json: row.try_get("local_json")?,
        remote_json: row.try_get("remote_json")?,
        created_at: row.try_get("created_at")?,
    })
}
