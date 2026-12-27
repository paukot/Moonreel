// SPDX-License-Identifier: GPL-3.0-or-later

//! The table `downloads` (docs/07-data-and-storage.md). Its rules are those of the queue in
//! `crates/downloads`, which is the only one to write it. An address of a stream has no place
//! here.

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteRow;
use sqlx::{FromRow, Row};
use ts_rs::TS;

use crate::settings::SubtitleHandling;
use crate::sources::{mode_name, mode_named};
use crate::{Database, StorageError};

/// Where a job stands (docs/06-downloads.md, States).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, sqlx::Type)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum DownloadState {
    Queued,
    Resolving,
    Downloading,
    Finishing,
    Paused,
    Failed,
    Completed,
    /// Stored only until the files of the job are gone, and the row with them.
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, sqlx::Type)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum DownloadTool {
    YtDlp,
    Ffmpeg,
}

/// What a job is made of. The rest of its row starts empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDownload {
    pub anilist_id: AnilistId,
    pub title: String,
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub quality: QualityPref,
    pub subtitles: SubtitleHandling,
    pub temp_dir: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadRow {
    pub id: i64,
    pub anilist_id: AnilistId,
    pub title: String,
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub quality: QualityPref,
    pub subtitles: SubtitleHandling,
    pub state: DownloadState,
    pub tool: Option<DownloadTool>,
    pub received_bytes: u64,
    pub total_bytes: Option<u64>,
    /// As the source writes it.
    pub quality_actual: Option<String>,
    pub attempts: u32,
    pub error_code: Option<String>,
    /// JSON.
    pub error_params: Option<String>,
    /// Unix seconds.
    pub not_before: Option<i64>,
    /// The video in the job folder is whole.
    pub downloaded: bool,
    pub temp_dir: String,
    pub created_at: i64,
}

impl FromRow<'_, SqliteRow> for DownloadRow {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        let unknown = |column: &str| sqlx::Error::ColumnDecode {
            index: column.into(),
            source: "not a value of this version".into(),
        };
        let mode: String = row.try_get("mode")?;
        let quality: String = row.try_get("quality_pref")?;
        let subtitles: String = row.try_get("subtitles")?;
        Ok(Self {
            id: row.try_get("id")?,
            anilist_id: AnilistId(row.try_get("anilist_id")?),
            title: row.try_get("title")?,
            episode: EpisodeNumber(row.try_get("episode")?),
            mode: mode_named(&mode).ok_or_else(|| unknown("mode"))?,
            quality: quality.try_into().map_err(|_| unknown("quality_pref"))?,
            subtitles: subtitles_named(&subtitles).ok_or_else(|| unknown("subtitles"))?,
            state: row.try_get("state")?,
            tool: row.try_get("tool")?,
            received_bytes: bytes(row.try_get("received_bytes")?),
            total_bytes: row.try_get::<Option<i64>, _>("total_bytes")?.map(bytes),
            quality_actual: row.try_get("quality_actual")?,
            attempts: row.try_get("attempts")?,
            error_code: row.try_get("error_code")?,
            error_params: row.try_get("error_params")?,
            not_before: row.try_get("not_before")?,
            downloaded: row.try_get("downloaded")?,
            temp_dir: row.try_get("temp_dir")?,
            created_at: row.try_get("created_at")?,
        })
    }
}

fn bytes(stored: i64) -> u64 {
    u64::try_from(stored).unwrap_or_default()
}

fn stored(bytes: u64) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

fn subtitles_name(subtitles: SubtitleHandling) -> &'static str {
    match subtitles {
        SubtitleHandling::Embed => "embed",
        SubtitleHandling::Sidecar => "sidecar",
        SubtitleHandling::None => "none",
    }
}

fn subtitles_named(name: &str) -> Option<SubtitleHandling> {
    match name {
        "embed" => Some(SubtitleHandling::Embed),
        "sidecar" => Some(SubtitleHandling::Sidecar),
        "none" => Some(SubtitleHandling::None),
        _ => None,
    }
}

impl Database {
    /// Every job in the order of the queue. A row that cannot be read is left out.
    pub async fn downloads(&self) -> Result<Vec<DownloadRow>, StorageError> {
        let rows = sqlx::query("SELECT * FROM downloads ORDER BY order_index, id")
            .fetch_all(self.reader())
            .await?;
        let readable = |row: &SqliteRow| {
            DownloadRow::from_row(row)
                .inspect_err(|error| tracing::warn!(%error, "a stored download is left out"))
                .ok()
        };
        Ok(rows.iter().filter_map(readable).collect())
    }

    /// Puts jobs at the end of the queue, all of them or none.
    pub async fn add_downloads(
        &self,
        jobs: &[NewDownload],
        now: i64,
    ) -> Result<Vec<DownloadRow>, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let mut rows = Vec::with_capacity(jobs.len());
        for job in jobs {
            let row = sqlx::query_as(
                "INSERT INTO downloads
                   (anilist_id, title, episode, episode_sort, mode, quality_pref, subtitles, state,
                    temp_dir, order_index, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'queued', ?8,
                         (SELECT coalesce(max(order_index), 0) + 1 FROM downloads), ?9, ?9)
                 RETURNING *",
            )
            .bind(job.anilist_id.0)
            .bind(&job.title)
            .bind(&job.episode.0)
            .bind(job.episode.sort_value())
            .bind(mode_name(Some(job.mode)))
            .bind(String::from(job.quality))
            .bind(subtitles_name(job.subtitles))
            .bind(&job.temp_dir)
            .bind(now)
            .fetch_one(&mut *transaction)
            .await?;
            rows.push(row);
        }
        transaction.commit().await?;
        Ok(rows)
    }

    /// Writes what changes of a job while it is worked on. Which show it is of stays: that
    /// changes with everything else of the show ([`Database::move_show`]).
    pub async fn save_download(&self, row: &DownloadRow, now: i64) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE downloads SET title = ?, state = ?, tool = ?, received_bytes = ?,
               total_bytes = ?, quality_actual = ?, attempts = ?, error_code = ?,
               error_params = ?, not_before = ?, downloaded = ?, updated_at = ?
             WHERE id = ?",
        )
        .bind(&row.title)
        .bind(row.state)
        .bind(row.tool)
        .bind(stored(row.received_bytes))
        .bind(row.total_bytes.map(stored))
        .bind(&row.quality_actual)
        .bind(row.attempts)
        .bind(&row.error_code)
        .bind(&row.error_params)
        .bind(row.not_before)
        .bind(row.downloaded)
        .bind(now)
        .bind(row.id)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// Puts the jobs in this order.
    pub async fn order_downloads(&self, ids: &[i64]) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        for (place, id) in (1_i64..).zip(ids) {
            sqlx::query("UPDATE downloads SET order_index = ? WHERE id = ?")
                .bind(place)
                .bind(id)
                .execute(&mut *transaction)
                .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    pub async fn delete_download(&self, id: i64) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM downloads WHERE id = ?")
            .bind(id)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    /// For the start of the app: nothing runs, whatever the rows of the last run say.
    pub async fn requeue_downloads(&self) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE downloads SET state = 'queued'
             WHERE state IN ('resolving', 'downloading', 'finishing')",
        )
        .execute(self.writer()?)
        .await?;
        Ok(())
    }
}
