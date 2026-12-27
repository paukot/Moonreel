// SPDX-License-Identifier: GPL-3.0-or-later

//! The table `downloads` (docs/07-data-and-storage.md). Its rules are those of the queue in
//! `crates/downloads`, which is the only one to write it. An address of a stream has no place
//! here.

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteRow;
use sqlx::{FromRow, Row, SqliteConnection};
use ts_rs::TS;

use crate::download_files::{FileSubtitles, Incomplete, NewFile, put_file};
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

/// Why the subtitles of a download are not as they were asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, sqlx::Type)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum SubtitleWarning {
    FetchFailed,
    /// They could not be put into the video, so they lie beside it.
    KeptBeside,
}

/// What the user wants done about a file that has the name of a download already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(rename_all = "snake_case")]
pub enum Conflict {
    /// It becomes the downloaded file.
    Adopt,
    Replace,
}

/// The file a job is about to put in its place, stored before it does. After a crash it helps
/// to tell whether the file in the target folder is this one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Placing {
    pub size_bytes: u64,
    pub subtitles: FileSubtitles,
    pub sidecar: Option<String>,
    pub incomplete: Option<Incomplete>,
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
    pub target_path: String,
}

#[derive(Debug, Clone, PartialEq)]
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
    /// Empty for a job of a version that did not name files yet.
    pub target_path: String,
    pub placing: Option<Placing>,
    pub subtitle_warning: Option<SubtitleWarning>,
    /// The check of the finished file has failed before.
    pub was_invalid: bool,
    /// The user wants the file although it is too short.
    pub keeps_anyway: bool,
    pub conflict: Option<Conflict>,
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
            target_path: row.try_get("target_path")?,
            placing: match row.try_get::<Option<String>, _>("placing")? {
                Some(json) => Some(serde_json::from_str(&json).map_err(|_| unknown("placing"))?),
                None => None,
            },
            subtitle_warning: row.try_get("subtitle_warning")?,
            was_invalid: row.try_get("was_invalid")?,
            keeps_anyway: row.try_get("keeps_anyway")?,
            conflict: row.try_get("conflict")?,
            created_at: row.try_get("created_at")?,
        })
    }
}

pub(crate) fn bytes(stored: i64) -> u64 {
    u64::try_from(stored).unwrap_or_default()
}

pub(crate) fn stored(bytes: u64) -> i64 {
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
                    temp_dir, target_path, order_index, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'queued', ?8, ?9,
                         (SELECT coalesce(max(order_index), 0) + 1 FROM downloads), ?10, ?10)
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
            .bind(&job.target_path)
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
        save(&mut *self.writer()?.acquire().await?, row, now).await
    }

    /// Stores a job whose file is in its place, and the file with it: both or neither.
    pub async fn complete_download(
        &self,
        row: &DownloadRow,
        file: &NewFile,
        now: i64,
    ) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        // A correction that the queue has not heard of yet may have moved the job.
        let show: Option<u32> = sqlx::query_scalar("SELECT anilist_id FROM downloads WHERE id = ?")
            .bind(row.id)
            .fetch_optional(&mut *transaction)
            .await?;
        let mut file = file.clone();
        file.anilist_id = show.map_or(file.anilist_id, AnilistId);
        put_file(&mut transaction, &file, now).await?;
        save(&mut transaction, row, now).await?;
        transaction.commit().await?;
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

async fn save(
    connection: &mut SqliteConnection,
    row: &DownloadRow,
    now: i64,
) -> Result<(), StorageError> {
    // A value of numbers, names and texts always becomes JSON.
    let placing = row.placing.as_ref().map(serde_json::to_string);
    sqlx::query(
        "UPDATE downloads SET title = ?, mode = ?, state = ?, tool = ?, received_bytes = ?,
           total_bytes = ?, quality_actual = ?, attempts = ?, error_code = ?,
           error_params = ?, not_before = ?, downloaded = ?, temp_dir = ?, target_path = ?,
           placing = ?, subtitle_warning = ?, was_invalid = ?, keeps_anyway = ?, conflict = ?,
           updated_at = ?
         WHERE id = ?",
    )
    .bind(&row.title)
    .bind(mode_name(Some(row.mode)))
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
    .bind(&row.temp_dir)
    .bind(&row.target_path)
    .bind(placing.and_then(Result::ok))
    .bind(row.subtitle_warning)
    .bind(row.was_invalid)
    .bind(row.keeps_anyway)
    .bind(row.conflict)
    .bind(now)
    .bind(row.id)
    .execute(connection)
    .await?;
    Ok(())
}
