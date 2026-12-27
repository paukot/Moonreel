// SPDX-License-Identifier: GPL-3.0-or-later

//! The table `download_files` (docs/07-data-and-storage.md): which episodes lie on the disk.

use std::path::{Path, PathBuf};

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteRow;
use sqlx::{FromRow, Row, SqliteConnection};
use ts_rs::TS;

use crate::downloads::{bytes, stored};
use crate::sources::{mode_name, mode_named};
use crate::{Database, StorageError};

/// Where the subtitles of a downloaded file are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, sqlx::Type)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum FileSubtitles {
    Embedded,
    Sidecar,
    None,
}

/// The lengths of a file the user kept although it is shorter than its episode should be.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Incomplete {
    pub found_s: f64,
    pub expected_s: f64,
}

/// A file as it is put into the index.
#[derive(Debug, Clone, PartialEq)]
pub struct NewFile {
    pub anilist_id: AnilistId,
    pub title: String,
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub path: String,
    pub size_bytes: u64,
    /// As the source writes it.
    pub quality: Option<String>,
    pub subtitles: FileSubtitles,
    /// The name of the subtitle file, in the folder of the video.
    pub sidecar: Option<String>,
    pub incomplete: Option<Incomplete>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DownloadFile {
    pub id: i64,
    pub file: NewFile,
    /// It was not there when it was last looked for.
    pub missing: bool,
    /// Unix seconds.
    pub added_at: i64,
}

impl FromRow<'_, SqliteRow> for DownloadFile {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        let mode: String = row.try_get("mode")?;
        let mode = mode_named(&mode).ok_or_else(|| sqlx::Error::ColumnDecode {
            index: "mode".into(),
            source: "not a value of this version".into(),
        })?;
        let found_s: Option<f64> = row.try_get("found_seconds")?;
        let expected_s: Option<f64> = row.try_get("expected_seconds")?;
        Ok(Self {
            id: row.try_get("id")?,
            file: NewFile {
                anilist_id: AnilistId(row.try_get("anilist_id")?),
                title: row.try_get("title")?,
                episode: EpisodeNumber(row.try_get("episode")?),
                mode,
                path: row.try_get("path")?,
                size_bytes: bytes(row.try_get("size_bytes")?),
                quality: row.try_get("quality")?,
                subtitles: row.try_get("subtitles")?,
                sidecar: row.try_get("sidecar")?,
                incomplete: found_s
                    .zip(expected_s)
                    .map(|(found_s, expected_s)| Incomplete {
                        found_s,
                        expected_s,
                    }),
            },
            missing: row.try_get("missing")?,
            added_at: row.try_get("added_at")?,
        })
    }
}

impl Database {
    /// The folders that hold, or are about to hold, files of the user: those of the indexed
    /// files and those the jobs write to. No deletion may touch them.
    pub async fn download_folders(&self) -> Result<Vec<PathBuf>, StorageError> {
        let files: Vec<String> = sqlx::query_scalar(
            "SELECT path FROM download_files
             UNION SELECT target_path FROM downloads WHERE target_path <> ''",
        )
        .fetch_all(self.reader())
        .await?;
        let jobs: Vec<String> = sqlx::query_scalar("SELECT DISTINCT temp_dir FROM downloads")
            .fetch_all(self.reader())
            .await?;
        let mut folders: Vec<PathBuf> = files
            .iter()
            .filter_map(|file| Path::new(file).parent().map(Path::to_owned))
            .chain(jobs.into_iter().map(PathBuf::from))
            .collect();
        folders.sort_unstable();
        folders.dedup();
        Ok(folders)
    }

    /// The downloaded files of a show in the order of its episodes, or with None of every show.
    /// A row that cannot be read is left out.
    pub async fn download_files(
        &self,
        show: Option<AnilistId>,
    ) -> Result<Vec<DownloadFile>, StorageError> {
        let rows = sqlx::query(
            "SELECT * FROM download_files WHERE ?1 IS NULL OR anilist_id = ?1
             ORDER BY anilist_id, episode_sort, episode, mode",
        )
        .bind(show.map(|show| show.0))
        .fetch_all(self.reader())
        .await?;
        let readable = |row: &SqliteRow| {
            DownloadFile::from_row(row)
                .inspect_err(|error| tracing::warn!(%error, "a stored file is left out"))
                .ok()
        };
        Ok(rows.iter().filter_map(readable).collect())
    }

    pub async fn download_file(&self, id: i64) -> Result<Option<DownloadFile>, StorageError> {
        Ok(sqlx::query_as("SELECT * FROM download_files WHERE id = ?")
            .bind(id)
            .fetch_optional(self.reader())
            .await?)
    }

    /// The file of an episode in a version, also when it is marked as missing.
    pub async fn downloaded_file(
        &self,
        show: AnilistId,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> Result<Option<DownloadFile>, StorageError> {
        Ok(sqlx::query_as(
            "SELECT * FROM download_files WHERE anilist_id = ? AND episode = ? AND mode = ?",
        )
        .bind(show.0)
        .bind(&episode.0)
        .bind(mode_name(Some(mode)))
        .fetch_optional(self.reader())
        .await?)
    }

    /// Stores what a look at the disk has shown: the size of the file, or None when it is gone.
    pub async fn set_file_found(&self, id: i64, size: Option<u64>) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE download_files SET missing = ?2 IS NULL, size_bytes = coalesce(?2, size_bytes)
             WHERE id = ?1",
        )
        .bind(id)
        .bind(size.map(stored))
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// Forgets a file. The disk is not touched.
    pub async fn delete_download_file(&self, id: i64) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM download_files WHERE id = ?")
            .bind(id)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }
}

/// Puts a file into the index, in place of one for the same episode or at the same path. It
/// always gets an ID of its own: whoever still looks at the old file must not speak of this one.
pub(crate) async fn put_file(
    connection: &mut SqliteConnection,
    file: &NewFile,
    now: i64,
) -> Result<(), StorageError> {
    let mode = mode_name(Some(file.mode));
    sqlx::query(
        "DELETE FROM download_files
         WHERE path = ? OR (anilist_id = ? AND episode = ? AND mode = ?)",
    )
    .bind(&file.path)
    .bind(file.anilist_id.0)
    .bind(&file.episode.0)
    .bind(mode)
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "INSERT INTO download_files
           (anilist_id, title, episode, episode_sort, mode, path, size_bytes, quality, subtitles,
            sidecar, found_seconds, expected_seconds, added_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(file.anilist_id.0)
    .bind(&file.title)
    .bind(&file.episode.0)
    .bind(file.episode.sort_value())
    .bind(mode)
    .bind(&file.path)
    .bind(stored(file.size_bytes))
    .bind(&file.quality)
    .bind(file.subtitles)
    .bind(&file.sidecar)
    .bind(file.incomplete.map(|lengths| lengths.found_s))
    .bind(file.incomplete.map(|lengths| lengths.expected_s))
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}
