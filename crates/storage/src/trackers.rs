// SPDX-License-Identifier: GPL-3.0-or-later

//! Storage for optional tracker OAuth accounts, per-show sync links, and conflict queue
//! (docs/08-metadata-and-trackers.md). Access/refresh tokens are never stored in SQLite.

use std::collections::BTreeMap;

use moonreel_common::ids::AnilistId;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;
use ts_rs::TS;

use crate::settings::TitleLanguage;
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

/// How an account writes its scores. Moonreel keeps them from 0 to 100 whatever it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum ScoreFormat {
    /// 0 to 100.
    Hundred,
    /// 0 to 10 with one decimal.
    TenDecimal,
    /// 0 to 10.
    Ten,
    /// Up to five stars.
    Stars,
    /// One of three faces.
    Faces,
}

/// What an entry says beside its status, progress and score. A field that the service did not
/// name, does not have or is not to be told about is None. One that is empty there is an empty
/// text, list, or 0.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EntryDetails {
    /// ISO date.
    pub started_on: Option<String>,
    pub finished_on: Option<String>,
    pub rewatches: Option<u32>,
    pub notes: Option<String>,
    pub private: Option<bool>,
    pub hidden_from_status_lists: Option<bool>,
    /// 0 to 2.
    pub priority: Option<u32>,
    /// Sorted.
    pub tags: Option<Vec<String>>,
    /// The custom lists of AniList, sorted.
    pub collections: Option<Vec<String>>,
    /// The parts of a score on AniList, by name. Only shown.
    pub advanced_scores: Option<BTreeMap<String, f64>>,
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
    /// None until it was asked for.
    pub score_format: Option<ScoreFormat>,
    pub avatar_url: Option<String>,
    /// The language it shows titles in.
    pub title_language: Option<TitleLanguage>,
    /// How many notifications wait there.
    pub unread: u32,
}

/// What a list says of the account it is of, beside its entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountLook {
    pub score_format: Option<ScoreFormat>,
    pub avatar_url: Option<String>,
    pub title_language: Option<TitleLanguage>,
    pub unread: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackerLink {
    pub tracker: TrackerKind,
    pub anilist_id: AnilistId,
    pub remote_media_id: String,
    pub remote_entry_id: Option<String>,
    pub remote_status: String,
    pub remote_progress: u32,
    pub remote_score: Option<u8>,
    /// Not known of a link that was made before these were synced.
    pub remote_details: Option<EntryDetails>,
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
        let rows = sqlx::query("SELECT * FROM tracker_accounts ORDER BY tracker")
            .fetch_all(self.reader())
            .await?;
        rows.into_iter().map(row_to_account).collect()
    }

    pub async fn tracker_account_get(
        &self,
        tracker: TrackerKind,
    ) -> Result<Option<TrackerAccount>, StorageError> {
        let row = sqlx::query("SELECT * FROM tracker_accounts WHERE tracker = ?")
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
                 signed_in_until, score_format, avatar_url, title_language, unread)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(tracker) DO UPDATE SET
                username = excluded.username,
                user_id = excluded.user_id,
                client_id = excluded.client_id,
                status = excluded.status,
                last_synced_at = coalesce(excluded.last_synced_at, last_synced_at),
                signed_in_until = excluded.signed_in_until,
                score_format = excluded.score_format,
                avatar_url = excluded.avatar_url,
                title_language = excluded.title_language,
                unread = excluded.unread",
        )
        .bind(account.tracker.as_str())
        .bind(&account.username)
        .bind(&account.user_id)
        .bind(&account.client_id)
        .bind(account.status.as_str())
        .bind(account.last_synced_at)
        .bind(account.created_at)
        .bind(account.signed_in_until)
        .bind(account.score_format)
        .bind(&account.avatar_url)
        .bind(account.title_language.map(name_of))
        .bind(account.unread)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// Keeps what was said of the account. What was not said stays as it is.
    pub async fn tracker_account_describe(
        &self,
        tracker: TrackerKind,
        look: &AccountLook,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE tracker_accounts SET
               score_format = coalesce(?, score_format), avatar_url = coalesce(?, avatar_url),
               title_language = coalesce(?, title_language), unread = ?
             WHERE tracker = ?",
        )
        .bind(look.score_format)
        .bind(&look.avatar_url)
        .bind(look.title_language.map(name_of))
        .bind(look.unread)
        .bind(tracker.as_str())
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// The notifications there were read.
    pub async fn tracker_account_has_read(&self, tracker: TrackerKind) -> Result<(), StorageError> {
        sqlx::query("UPDATE tracker_accounts SET unread = 0 WHERE tracker = ?")
            .bind(tracker.as_str())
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
        sqlx::query("DELETE FROM catalog_answers WHERE key GLOB ? || '*'")
            .bind(account_answers(tracker))
            .execute(&mut *transaction)
            .await?;
        if tracker == TrackerKind::Anilist {
            for sql in [
                "UPDATE collections SET on_anilist = 0",
                "DELETE FROM favourites",
            ] {
                sqlx::query(sql).execute(&mut *transaction).await?;
            }
        }
        transaction.commit().await?;
        Ok(())
    }

    pub async fn tracker_links_list(
        &self,
        tracker: TrackerKind,
    ) -> Result<Vec<TrackerLink>, StorageError> {
        let rows = sqlx::query("SELECT * FROM tracker_links WHERE tracker = ?")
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
        let row = sqlx::query("SELECT * FROM tracker_links WHERE tracker = ? AND anilist_id = ?")
            .bind(tracker.as_str())
            .bind(anilist_id.0)
            .fetch_optional(self.reader())
            .await?;
        row.map(row_to_link).transpose()
    }

    /// The shows on a list here that the tracker has no entry for, the last changed first. A
    /// tracker without an account misses none.
    pub async fn not_on_tracker(
        &self,
        tracker: TrackerKind,
    ) -> Result<Vec<AnilistId>, StorageError> {
        let ids: Vec<u32> = sqlx::query_scalar(
            "SELECT l.anilist_id FROM library_entries AS l
             WHERE EXISTS (SELECT 1 FROM tracker_accounts WHERE tracker = ?1)
               AND NOT EXISTS (SELECT 1 FROM tracker_links AS t
                               WHERE t.tracker = ?1 AND t.anilist_id = l.anilist_id
                                 AND NOT t.local_removed)
             ORDER BY l.updated_at DESC, l.anilist_id",
        )
        .bind(tracker.as_str())
        .fetch_all(self.reader())
        .await?;
        Ok(ids.into_iter().map(AnilistId).collect())
    }

    pub async fn tracker_link_upsert(&self, link: &TrackerLink) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO tracker_links
                (tracker, anilist_id, remote_media_id, remote_entry_id,
                 remote_status, remote_progress, remote_score,
                 remote_details, synced_local_updated_at, local_removed)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(tracker, anilist_id) DO UPDATE SET
                remote_media_id = excluded.remote_media_id,
                remote_entry_id = excluded.remote_entry_id,
                remote_status = excluded.remote_status,
                remote_progress = excluded.remote_progress,
                remote_score = excluded.remote_score,
                remote_details = excluded.remote_details,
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
        .bind(
            link.remote_details
                .as_ref()
                .map(|details| json!(details).to_string()),
        )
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

const LANGUAGES: [TitleLanguage; 3] = [
    TitleLanguage::English,
    TitleLanguage::Romaji,
    TitleLanguage::Native,
];

fn name_of(language: TitleLanguage) -> &'static str {
    match language {
        TitleLanguage::English => "english",
        TitleLanguage::Romaji => "romaji",
        TitleLanguage::Native => "native",
    }
}

/// The answer that holds what MyAnimeList suggests, as AniList IDs with the best first.
pub const SUGGESTIONS: &str = "suggestions";

/// What the keys of the answers begin with that are about an account. They go with it.
pub fn account_answers(tracker: TrackerKind) -> String {
    format!("account:{}:", tracker.as_str())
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
        score_format: row.try_get("score_format")?,
        avatar_url: row.try_get("avatar_url")?,
        title_language: row
            .try_get::<Option<String>, _>("title_language")?
            .and_then(|name| LANGUAGES.into_iter().find(|one| name_of(*one) == name)),
        unread: row.try_get("unread")?,
    })
}

fn row_to_link(row: sqlx::sqlite::SqliteRow) -> Result<TrackerLink, StorageError> {
    let anilist_raw: i64 = row.try_get("anilist_id")?;
    let progress_raw: i64 = row.try_get("remote_progress")?;
    let score_raw: Option<i64> = row.try_get("remote_score")?;
    let local_removed_raw: i64 = row.try_get("local_removed")?;
    let details: Option<String> = row.try_get("remote_details")?;
    Ok(TrackerLink {
        tracker: TrackerKind::parse(&row.try_get::<String, _>("tracker")?)?,
        anilist_id: AnilistId(u32::try_from(anilist_raw).unwrap_or(0)),
        remote_media_id: row.try_get("remote_media_id")?,
        remote_entry_id: row.try_get("remote_entry_id")?,
        remote_status: row.try_get("remote_status")?,
        remote_progress: progress_raw.try_into().unwrap_or(0),
        remote_score: score_raw.and_then(|v| u8::try_from(v).ok()),
        remote_details: details.and_then(|details| serde_json::from_str(&details).ok()),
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
