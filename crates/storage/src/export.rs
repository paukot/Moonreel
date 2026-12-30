// SPDX-License-Identifier: GPL-3.0-or-later

//! The library as one file, to keep or to move to another computer
//! (docs/07-data-and-storage.md, Moonreel's own export). `import.rs` reads it back.

use std::io;
use std::path::Path;

use moonreel_common::ids::Mode;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteRow;
use sqlx::{FromRow, Row, SqliteConnection};

use crate::library::{LibraryEntry, day_of, entry_columns};
use crate::replace::write_replacing;
use crate::sources::mode_named;
use crate::{Database, LibraryStatus, StorageError};

/// What the `format` of the file says.
pub const FORMAT: &str = "moonreel-library";
/// The newest `version` this build writes and reads. The second one came with shows that are
/// watched again, which the first does not know.
pub const VERSION: u32 = 2;
/// The largest file that is written or read. Some 300 000 sittings.
pub const LARGEST_FILE: u64 = 64 * 1024 * 1024;

/// The whole file. A list that is left out is empty.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibraryFile {
    pub format: String,
    pub version: u32,
    pub exported_at: String,
    /// The shows on a list.
    #[serde(default)]
    pub entries: Vec<FileEntry>,
    /// What names the shows that are on no list and have rows below.
    #[serde(default)]
    pub shows: Vec<FileShow>,
    #[serde(default)]
    pub progress: Vec<FileProgress>,
    #[serde(default)]
    pub history: Vec<FileSitting>,
    /// The shows removed from Continue watching.
    #[serde(default)]
    pub hidden: Vec<FileHidden>,
    /// The names of all collections, also of those without a show.
    #[serde(default)]
    pub collections: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileEntry {
    pub anilist_id: u32,
    pub mal_id: Option<u32>,
    /// What to call the show until AniList has said it.
    pub title: Option<String>,
    pub status: LibraryStatus,
    #[serde(default)]
    pub progress: u32,
    /// 0 to 100.
    pub score: Option<u32>,
    pub started_on: Option<String>,
    pub finished_on: Option<String>,
    #[serde(default)]
    pub rewatches: u32,
    pub notes: Option<String>,
    #[serde(default)]
    pub private: bool,
    #[serde(default)]
    pub hidden_from_status_lists: bool,
    #[serde(default)]
    pub priority: u32,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub collections: Vec<String>,
    pub added_at: Option<i64>,
    pub updated_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct FileShow {
    pub anilist_id: u32,
    pub mal_id: Option<u32>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileProgress {
    pub anilist_id: u32,
    pub episode: String,
    #[serde(default)]
    pub position_s: f64,
    pub duration_s: Option<f64>,
    #[serde(default)]
    pub watched: bool,
    pub watched_at: Option<i64>,
    pub mode: Option<Mode>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileSitting {
    pub anilist_id: u32,
    pub episode: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    #[serde(default)]
    pub seconds_watched: f64,
    /// The back end that played it, by the name the settings use. A file may leave it out.
    pub backend: Option<String>,
    #[serde(default)]
    pub was_local: bool,
    pub mode: Option<Mode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct FileHidden {
    pub anilist_id: u32,
    pub hidden_at: i64,
}

impl LibraryFile {
    /// Puts the file in place as a whole: one that was there stays when this fails.
    pub fn write(&self, file: &Path) -> Result<(), StorageError> {
        let failed = |source| StorageError::ExportFailed {
            path: file.to_owned(),
            source,
        };
        let content = serde_json::to_vec_pretty(self).map_err(|error| failed(error.into()))?;
        // It would be refused when read back.
        if content.len() as u64 > LARGEST_FILE {
            return Err(failed(io::Error::other(
                "the library is too large for one file",
            )));
        }
        write_replacing(file, &content).map_err(failed)
    }
}

/// What the source or AniList calls a show: AniList's own word first, which is the same
/// whatever language the user has chosen.
macro_rules! title_of {
    ($id:literal) => {
        concat!(
            "coalesce(nullif(s.title_romaji, ''), nullif(s.title_english, ''),
                      nullif(s.title_native, ''),
                      (SELECT source_title FROM source_refs AS r
                       WHERE r.anilist_id = ",
            $id,
            " AND r.source_title <> '' ORDER BY r.updated_at DESC LIMIT 1)) AS title"
        )
    };
}

impl Database {
    /// The day of `now` where the user is, for the name of a file.
    pub async fn local_day(&self, now: i64) -> Result<String, StorageError> {
        let mut reader = self.reader().acquire().await?;
        Ok(day_of(&mut reader, now).await?)
    }

    /// Everything the user did that belongs to them: the lists, the marks and positions, the
    /// history and the shows removed from Continue watching.
    pub async fn export_library(&self, now: i64) -> Result<LibraryFile, StorageError> {
        // One state of the database for all of it.
        let mut reader = self.reader().begin().await?;
        let exported_at =
            sqlx::query_scalar("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?, 'unixepoch')")
                .bind(now)
                .fetch_one(&mut *reader)
                .await?;
        let entries = sqlx::query(concat!(
            "SELECT ",
            entry_columns!(),
            ", s.mal_id, ",
            title_of!("l.anilist_id"),
            " FROM library_entries AS l LEFT JOIN shows AS s ON s.anilist_id = l.anilist_id
             ORDER BY l.anilist_id"
        ))
        .fetch_all(&mut *reader)
        .await?;
        let entries = entries.iter().map(file_entry).collect::<Result<_, _>>()?;
        let shows = sqlx::query_as(concat!(
            "SELECT i.anilist_id, s.mal_id, ",
            title_of!("i.anilist_id"),
            " FROM (SELECT anilist_id FROM watch_progress
                    UNION SELECT anilist_id FROM history_events
                    UNION SELECT anilist_id FROM continue_hidden) AS i
              LEFT JOIN shows AS s ON s.anilist_id = i.anilist_id
              WHERE i.anilist_id NOT IN (SELECT anilist_id FROM library_entries)
              ORDER BY i.anilist_id"
        ))
        .fetch_all(&mut *reader)
        .await?;
        let progress = progress_rows(&mut reader).await?;
        let history = sittings(&mut reader).await?;
        let hidden =
            sqlx::query_as("SELECT anilist_id, hidden_at FROM continue_hidden ORDER BY anilist_id")
                .fetch_all(&mut *reader)
                .await?;
        let collections = sqlx::query_scalar("SELECT name FROM collections ORDER BY name")
            .fetch_all(&mut *reader)
            .await?;
        Ok(LibraryFile {
            format: FORMAT.into(),
            version: VERSION,
            exported_at,
            entries,
            shows,
            progress,
            history,
            hidden,
            collections,
        })
    }
}

fn file_entry(row: &SqliteRow) -> Result<FileEntry, sqlx::Error> {
    let entry = LibraryEntry::from_row(row)?;
    Ok(FileEntry {
        anilist_id: row.try_get("anilist_id")?,
        mal_id: row.try_get("mal_id")?,
        title: row.try_get("title")?,
        status: entry.status,
        progress: entry.progress,
        score: entry.score,
        started_on: entry.started_on,
        finished_on: entry.finished_on,
        rewatches: entry.rewatches,
        notes: entry.notes,
        private: entry.private,
        hidden_from_status_lists: entry.hidden_from_status_lists,
        priority: entry.priority,
        tags: entry.tags,
        collections: entry.collections,
        added_at: Some(entry.created_at),
        updated_at: Some(entry.updated_at),
    })
}

async fn progress_rows(
    connection: &mut SqliteConnection,
) -> Result<Vec<FileProgress>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT anilist_id, episode, position_s, duration_s, watched, watched_at, mode, updated_at
         FROM watch_progress ORDER BY anilist_id, episode_sort, episode",
    )
    .fetch_all(connection)
    .await?;
    rows.iter()
        .map(|row| {
            let mode: Option<String> = row.try_get("mode")?;
            Ok(FileProgress {
                anilist_id: row.try_get("anilist_id")?,
                episode: row.try_get("episode")?,
                position_s: row.try_get("position_s")?,
                duration_s: row.try_get("duration_s")?,
                watched: row.try_get("watched")?,
                watched_at: row.try_get("watched_at")?,
                mode: mode.as_deref().and_then(mode_named),
                updated_at: row.try_get("updated_at")?,
            })
        })
        .collect()
}

async fn sittings(connection: &mut SqliteConnection) -> Result<Vec<FileSitting>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT anilist_id, episode, started_at, ended_at, seconds_watched, backend, was_local, mode
         FROM history_events ORDER BY started_at, id",
    )
    .fetch_all(connection)
    .await?;
    rows.iter()
        .map(|row| {
            let mode: Option<String> = row.try_get("mode")?;
            Ok(FileSitting {
                anilist_id: row.try_get("anilist_id")?,
                episode: row.try_get("episode")?,
                started_at: row.try_get("started_at")?,
                ended_at: row.try_get("ended_at")?,
                seconds_watched: row.try_get("seconds_watched")?,
                backend: row.try_get("backend")?,
                was_local: row.try_get("was_local")?,
                mode: mode.as_deref().and_then(mode_named),
            })
        })
        .collect()
}
