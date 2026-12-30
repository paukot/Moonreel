// SPDX-License-Identifier: GPL-3.0-or-later

//! Local-first anime library persistence (`library_roots`, `local_groups`, `local_files`).
//! See docs/04-local-library.md and docs/07-data-and-storage.md.

use std::collections::{HashMap, HashSet};

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqliteConnection};
use ts_rs::TS;

use crate::shows::{id_list, not_flagged};
use crate::{Database, StorageError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, sqlx::Type)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum GroupKind {
    Series,
    Movie,
    Ova,
    Special,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, sqlx::Type)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum MatchStatus {
    Matched,
    NeedsReview,
    Unmatched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, sqlx::Type)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum MediaFileKind {
    Episode,
    Movie,
    Ova,
    Special,
    Extra,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, FromRow)]
#[ts(export)]
pub struct LibraryRoot {
    pub id: i64,
    pub path: String,
    pub label: String,
    pub enabled: bool,
    pub last_scanned_at: Option<i64>,
    /// How many files of it are there, matched to a show or not, and their size.
    pub files: i64,
    pub bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LocalGroup {
    pub id: i64,
    pub root_id: i64,
    pub rel_path: String,
    pub parsed_title: String,
    pub parsed_season: Option<u32>,
    pub parsed_part: Option<u32>,
    pub parsed_year: Option<u32>,
    pub inferred_kind: GroupKind,
    pub anilist_id: Option<AnilistId>,
    pub match_status: MatchStatus,
    pub confidence: Option<f64>,
    pub manual: bool,
    pub updated_at: i64,
    /// When AniList last answered what this is, as its name is read now.
    #[serde(skip)]
    #[ts(skip)]
    pub asked_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NewLocalGroup {
    pub root_id: i64,
    pub rel_path: String,
    pub parsed_title: String,
    pub parsed_season: Option<u32>,
    pub parsed_part: Option<u32>,
    pub parsed_year: Option<u32>,
    pub inferred_kind: GroupKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LocalMediaFile {
    pub id: i64,
    pub group_id: i64,
    pub anilist_id: Option<AnilistId>,
    pub path: String,
    pub size_bytes: u64,
    pub mtime_unix: i64,
    /// The number within the show the file is linked to.
    pub episode: Option<EpisodeNumber>,
    /// The number in the file's name, which may run on over the seasons.
    #[serde(skip)]
    #[ts(skip)]
    pub file_episode: Option<EpisodeNumber>,
    pub episode_sort: f64,
    pub kind: MediaFileKind,
    pub variant: Option<String>,
    pub sidecar_path: Option<String>,
    pub resolution: Option<String>,
    pub audio_tags: Option<String>,
    pub video_codec: Option<String>,
    pub release_group: Option<String>,
    pub missing: bool,
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewLocalMediaFile {
    pub group_id: i64,
    pub anilist_id: Option<AnilistId>,
    pub path: String,
    pub size_bytes: u64,
    pub mtime_unix: i64,
    /// The number in the file's name.
    pub episode: Option<EpisodeNumber>,
    pub kind: MediaFileKind,
    pub variant: Option<String>,
    pub sidecar_path: Option<String>,
    pub resolution: Option<String>,
    pub audio_tags: Option<String>,
    pub video_codec: Option<String>,
    pub release_group: Option<String>,
}

/// A file with a higher number than the show it is linked to has episodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileBeyondShow {
    pub id: i64,
    pub group_id: i64,
    pub group_kind: GroupKind,
    pub anilist_id: AnilistId,
    pub episode: u32,
    pub episodes_total: u32,
}

/// Summary of what is locally available for a given AniList show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LocalAvailability {
    pub episode_count: u32,
    pub movie_count: u32,
    pub extra_count: u32,
    pub has_files: bool,
    pub last_added_at: i64,
    pub total_bytes: u64,
    pub missing_count: u32,
}

/// Where the files of a show are, and what their names say of them.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS)]
#[ts(export)]
pub struct LocalMakeup {
    pub folders: Vec<FolderShare>,
    /// Such as "1080p", each once, in no order of size.
    pub resolutions: Vec<String>,
    /// Whether some of the files say they have two sound tracks.
    pub dual_audio: bool,
}

/// How much of a show one folder of the library holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FolderShare {
    pub root_id: i64,
    pub bytes: i64,
}

#[derive(FromRow)]
struct GroupRow {
    id: i64,
    root_id: i64,
    rel_path: String,
    parsed_title: String,
    parsed_season: Option<i64>,
    parsed_part: Option<i64>,
    parsed_year: Option<i64>,
    inferred_kind: GroupKind,
    anilist_id: Option<i64>,
    match_status: MatchStatus,
    confidence: Option<f64>,
    manual: bool,
    updated_at: i64,
    asked_at: Option<i64>,
}

impl From<GroupRow> for LocalGroup {
    fn from(row: GroupRow) -> Self {
        Self {
            id: row.id,
            root_id: row.root_id,
            rel_path: row.rel_path,
            parsed_title: row.parsed_title,
            parsed_season: row.parsed_season.and_then(|v| u32::try_from(v).ok()),
            parsed_part: row.parsed_part.and_then(|v| u32::try_from(v).ok()),
            parsed_year: row.parsed_year.and_then(|v| u32::try_from(v).ok()),
            inferred_kind: row.inferred_kind,
            anilist_id: row
                .anilist_id
                .and_then(|v| u32::try_from(v).ok())
                .map(AnilistId),
            match_status: row.match_status,
            confidence: row.confidence,
            manual: row.manual,
            updated_at: row.updated_at,
            asked_at: row.asked_at,
        }
    }
}

#[derive(FromRow)]
struct FileRow {
    id: i64,
    group_id: i64,
    anilist_id: Option<i64>,
    path: String,
    size_bytes: i64,
    mtime_unix: i64,
    episode: Option<String>,
    file_episode: Option<String>,
    episode_sort: f64,
    kind: MediaFileKind,
    variant: Option<String>,
    sidecar_path: Option<String>,
    resolution: Option<String>,
    audio_tags: Option<String>,
    video_codec: Option<String>,
    release_group: Option<String>,
    missing: bool,
    added_at: i64,
}

impl From<FileRow> for LocalMediaFile {
    fn from(row: FileRow) -> Self {
        Self {
            id: row.id,
            group_id: row.group_id,
            anilist_id: row
                .anilist_id
                .and_then(|v| u32::try_from(v).ok())
                .map(AnilistId),
            path: row.path,
            size_bytes: u64::try_from(row.size_bytes).unwrap_or(0),
            mtime_unix: row.mtime_unix,
            episode: row.episode.map(EpisodeNumber),
            file_episode: row.file_episode.map(EpisodeNumber),
            episode_sort: row.episode_sort,
            kind: row.kind,
            variant: row.variant,
            sidecar_path: row.sidecar_path,
            resolution: row.resolution,
            audio_tags: row.audio_tags,
            video_codec: row.video_codec,
            release_group: row.release_group,
            missing: row.missing,
            added_at: row.added_at,
        }
    }
}

/// Whether a file that is stored already stays linked as it is: nothing changed of what its
/// link was made from.
macro_rules! keeps_place {
    () => {
        "local_files.anilist_id IS NOT NULL
         AND local_files.group_id = excluded.group_id
         AND local_files.file_episode IS excluded.file_episode"
    };
}

/// Gives the folders of one show to another, as chosen by hand: scans leave them alone then.
/// The same show again settles a guess, and the files stay where they were placed.
pub(crate) async fn rematch_groups(
    connection: &mut SqliteConnection,
    from: AnilistId,
    to: AnilistId,
    now: i64,
) -> Result<bool, sqlx::Error> {
    if from != to {
        sqlx::query(
            "UPDATE local_files
             SET anilist_id = ?, episode = file_episode,
                 episode_sort = coalesce(CAST(file_episode AS REAL), 0)
             WHERE group_id IN (SELECT id FROM local_groups WHERE anilist_id = ?)",
        )
        .bind(to.0)
        .bind(from.0)
        .execute(&mut *connection)
        .await?;
    }
    let groups = sqlx::query(
        "UPDATE local_groups
         SET anilist_id = ?, match_status = 'matched', confidence = 1, manual = 1, updated_at = ?
         WHERE anilist_id = ?",
    )
    .bind(to.0)
    .bind(now)
    .bind(from.0)
    .execute(connection)
    .await?;
    Ok(groups.rows_affected() > 0)
}

impl Database {
    pub async fn library_roots(&self) -> Result<Vec<LibraryRoot>, StorageError> {
        let rows = sqlx::query_as::<_, LibraryRoot>(
            "SELECT r.id, r.path, r.label, r.enabled, r.last_scanned_at,
                    count(f.id) AS files, coalesce(sum(f.size_bytes), 0) AS bytes
             FROM library_roots AS r
             LEFT JOIN local_groups AS g ON g.root_id = r.id
             LEFT JOIN local_files AS f ON f.group_id = g.id AND NOT f.missing
             GROUP BY r.id ORDER BY r.id",
        )
        .fetch_all(self.reader())
        .await?;
        Ok(rows)
    }

    pub async fn add_library_root(
        &self,
        path: &str,
        label: &str,
    ) -> Result<LibraryRoot, StorageError> {
        let writer = self.writer()?;
        let id = sqlx::query_scalar::<_, i64>(
            "INSERT INTO library_roots (path, label, enabled) VALUES (?, ?, 1) RETURNING id",
        )
        .bind(path)
        .bind(label)
        .fetch_one(writer)
        .await?;
        Ok(LibraryRoot {
            id,
            path: path.to_owned(),
            label: label.to_owned(),
            enabled: true,
            last_scanned_at: None,
            files: 0,
            bytes: 0,
        })
    }

    pub async fn set_library_root_enabled(
        &self,
        id: i64,
        enabled: bool,
    ) -> Result<(), StorageError> {
        let writer = self.writer()?;
        sqlx::query("UPDATE library_roots SET enabled = ? WHERE id = ?")
            .bind(enabled)
            .bind(id)
            .execute(writer)
            .await?;
        Ok(())
    }

    pub async fn mark_root_scanned(&self, id: i64, at: i64) -> Result<(), StorageError> {
        let writer = self.writer()?;
        sqlx::query("UPDATE library_roots SET last_scanned_at = ? WHERE id = ?")
            .bind(at)
            .bind(id)
            .execute(writer)
            .await?;
        Ok(())
    }

    pub async fn remove_library_root(&self, id: i64) -> Result<(), StorageError> {
        let writer = self.writer()?;
        sqlx::query("DELETE FROM library_roots WHERE id = ?")
            .bind(id)
            .execute(writer)
            .await?;
        Ok(())
    }

    /// Inserts or updates a local group by `(root_id, rel_path)`. Its match stays. One that was
    /// not made by hand, and was found for another reading of the name, is only one to check
    /// now: the matcher tries again.
    pub async fn upsert_local_group(
        &self,
        group: &NewLocalGroup,
        now: i64,
    ) -> Result<LocalGroup, StorageError> {
        // Every scan comes here with every folder, and nearly all are as they were: a scan must
        // not write to the disk for those.
        let same = sqlx::query_as::<_, GroupRow>(
            "SELECT * FROM local_groups
             WHERE root_id = ? AND rel_path = ?
               AND (parsed_title, parsed_season, parsed_part, parsed_year, inferred_kind)
                 IS (?, ?, ?, ?, ?)",
        )
        .bind(group.root_id)
        .bind(&group.rel_path)
        .bind(&group.parsed_title)
        .bind(group.parsed_season.map(i64::from))
        .bind(group.parsed_part.map(i64::from))
        .bind(group.parsed_year.map(i64::from))
        .bind(group.inferred_kind)
        .fetch_optional(self.reader())
        .await?;
        if let Some(row) = same {
            return Ok(row.into());
        }
        let writer = self.writer()?;
        let row = sqlx::query_as::<_, GroupRow>(
            "INSERT INTO local_groups
               (root_id, rel_path, parsed_title, parsed_season, parsed_part, parsed_year, inferred_kind, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (root_id, rel_path) DO UPDATE SET
               match_status = CASE
                 WHEN match_status = 'matched' AND NOT manual
                   AND (parsed_title, parsed_season, parsed_part, inferred_kind)
                     IS NOT (excluded.parsed_title, excluded.parsed_season,
                             excluded.parsed_part, excluded.inferred_kind)
                 THEN 'needs_review' ELSE match_status END,
               asked_at = CASE
                 WHEN (parsed_title, parsed_season, parsed_part, parsed_year, inferred_kind)
                   IS NOT (excluded.parsed_title, excluded.parsed_season, excluded.parsed_part,
                           excluded.parsed_year, excluded.inferred_kind)
                 THEN NULL ELSE asked_at END,
               parsed_title = excluded.parsed_title,
               parsed_season = excluded.parsed_season,
               parsed_part = excluded.parsed_part,
               parsed_year = excluded.parsed_year,
               inferred_kind = excluded.inferred_kind,
               updated_at = excluded.updated_at
             RETURNING *",
        )
        .bind(group.root_id)
        .bind(&group.rel_path)
        .bind(&group.parsed_title)
        .bind(group.parsed_season.map(i64::from))
        .bind(group.parsed_part.map(i64::from))
        .bind(group.parsed_year.map(i64::from))
        .bind(group.inferred_kind)
        .bind(now)
        .fetch_one(writer)
        .await?;
        Ok(row.into())
    }

    /// Links a group (and all of its files) to an AniList ID.
    pub async fn set_group_match(
        &self,
        group_id: i64,
        anilist_id: Option<AnilistId>,
        status: MatchStatus,
        confidence: Option<f64>,
        manual: bool,
        now: i64,
    ) -> Result<(), StorageError> {
        let writer = self.writer()?;
        let mut tx = writer.begin().await?;
        let id_val = anilist_id.map(|id| i64::from(id.0));
        let before: Option<(Option<i64>, MatchStatus)> =
            sqlx::query_as("SELECT anilist_id, match_status FROM local_groups WHERE id = ?")
                .bind(group_id)
                .fetch_optional(&mut *tx)
                .await?;
        let updated = sqlx::query(
            "UPDATE local_groups
             SET anilist_id = ?, match_status = ?, confidence = ?, manual = ?, updated_at = ?
             WHERE id = ? AND (? OR NOT manual)",
        )
        .bind(id_val)
        .bind(status)
        .bind(confidence)
        .bind(manual)
        .bind(now)
        .bind(group_id)
        .bind(manual)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() == 0 {
            return Ok(());
        }
        // The same show found again, or a guess that is confirmed, leaves the files where they
        // were placed.
        let same = before.is_some_and(|(id, _)| id == id_val);
        let settled = before.is_some_and(|(_, status)| status != MatchStatus::NeedsReview);
        let all_files = !same || (manual && settled);
        sqlx::query(
            "UPDATE local_files
             SET anilist_id = ?, episode = file_episode,
                 episode_sort = coalesce(CAST(file_episode AS REAL), 0)
             WHERE group_id = ? AND (? OR anilist_id IS NULL)",
        )
        .bind(id_val)
        .bind(group_id)
        .bind(all_files)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Makes a match that was not made by hand one to check.
    pub async fn doubt_group_match(&self, group_id: i64) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE local_groups SET match_status = 'needs_review'
             WHERE id = ? AND match_status = 'matched' AND NOT manual",
        )
        .bind(group_id)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    /// Whether a folder of the library is matched to the show, by a guess too.
    pub async fn has_local_groups(&self, show: AnilistId) -> Result<bool, StorageError> {
        Ok(
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM local_groups WHERE anilist_id = ?)")
                .bind(show.0)
                .fetch_one(self.reader())
                .await?,
        )
    }

    /// Gives the folders of `from` to `to` by the user's word, and nothing that was recorded.
    /// False when it has none.
    pub async fn rematch_local_groups(
        &self,
        from: AnilistId,
        to: AnilistId,
        now: i64,
    ) -> Result<bool, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let moved = rematch_groups(&mut transaction, from, to, now).await?;
        transaction.commit().await?;
        Ok(moved)
    }

    /// Notes that AniList answered what a group is.
    pub async fn set_group_asked(&self, group_id: i64, now: i64) -> Result<(), StorageError> {
        sqlx::query("UPDATE local_groups SET asked_at = ? WHERE id = ?")
            .bind(now)
            .bind(group_id)
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    /// Lets the next scan ask for every group again.
    pub async fn forget_groups_asked(&self) -> Result<(), StorageError> {
        sqlx::query("UPDATE local_groups SET asked_at = NULL WHERE asked_at IS NOT NULL")
            .execute(self.writer()?)
            .await?;
        Ok(())
    }

    /// The files of a library folder with a whole number above the count of the show their
    /// group is linked to, where that was not done by hand.
    ///
    /// A folder of a later season counts from 1 in some releases and from the first season in
    /// others. Only a file within the count tells which, so without one it is left out.
    pub async fn local_files_beyond_show(
        &self,
        root_id: i64,
    ) -> Result<Vec<FileBeyondShow>, StorageError> {
        let rows: Vec<(i64, i64, GroupKind, u32, u32, u32)> = sqlx::query_as(
            "SELECT f.id, g.id, g.inferred_kind, s.anilist_id,
                    CAST(f.file_episode AS INTEGER), s.episodes_total
             FROM local_files AS f
             JOIN local_groups AS g ON g.id = f.group_id
             JOIN shows AS s ON s.anilist_id = g.anilist_id
             WHERE g.root_id = ? AND NOT g.manual AND NOT f.missing
               AND f.anilist_id = g.anilist_id
               AND f.kind NOT IN ('extra', 'movie')
               AND (f.kind = 'episode' OR g.inferred_kind <> 'series')
               AND f.file_episode NOT LIKE '%.%'
               AND CAST(f.file_episode AS INTEGER) > s.episodes_total
               AND (coalesce(g.parsed_season, 1) <= 1 OR EXISTS (
                 SELECT 1 FROM local_files AS other
                 WHERE other.group_id = g.id AND other.kind = 'episode'
                   AND CAST(other.file_episode AS REAL) <= s.episodes_total))
             ORDER BY f.id",
        )
        .bind(root_id)
        .fetch_all(self.reader())
        .await?;
        let files = rows.into_iter().map(
            |(id, group_id, group_kind, anilist_id, episode, episodes_total)| FileBeyondShow {
                id,
                group_id,
                group_kind,
                anilist_id: AnilistId(anilist_id),
                episode,
                episodes_total,
            },
        );
        Ok(files.collect())
    }

    /// Links one file to another show than its group, as that episode of it. Nothing happens
    /// when the group was matched otherwise meanwhile.
    pub async fn place_local_file(
        &self,
        file: &FileBeyondShow,
        anilist_id: AnilistId,
        episode: &EpisodeNumber,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "UPDATE local_files SET anilist_id = ?, episode = ?, episode_sort = ?
             WHERE id = ? AND anilist_id = ?
               AND NOT (SELECT manual FROM local_groups WHERE id = group_id)",
        )
        .bind(anilist_id.0)
        .bind(&episode.0)
        .bind(episode.sort_value())
        .bind(file.id)
        .bind(file.anilist_id.0)
        .execute(self.writer()?)
        .await?;
        Ok(())
    }

    pub async fn local_group(&self, id: i64) -> Result<Option<LocalGroup>, StorageError> {
        let row = sqlx::query_as::<_, GroupRow>("SELECT * FROM local_groups WHERE id = ?")
            .bind(id)
            .fetch_optional(self.reader())
            .await?;
        Ok(row.map(Into::into))
    }

    pub async fn unmatched_local_groups(&self) -> Result<Vec<LocalGroup>, StorageError> {
        let rows = sqlx::query_as::<_, GroupRow>(
            "SELECT *
             FROM local_groups
             WHERE match_status IN ('unmatched', 'needs_review')
               AND EXISTS (SELECT 1 FROM local_files AS f
                           WHERE f.group_id = local_groups.id AND NOT f.missing)
             ORDER BY updated_at DESC",
        )
        .fetch_all(self.reader())
        .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn upsert_local_file(
        &self,
        file: &NewLocalMediaFile,
        now: i64,
    ) -> Result<LocalMediaFile, StorageError> {
        let writer = self.writer()?;
        let episode_text = file.episode.as_ref().map(|ep| ep.0.as_str());
        let episode_sort = file.episode.as_ref().map_or(0.0, EpisodeNumber::sort_value);
        let size = i64::try_from(file.size_bytes).unwrap_or(i64::MAX);
        let row = sqlx::query_as::<_, FileRow>(concat!(
            "INSERT INTO local_files
               (group_id, anilist_id, path, size_bytes, mtime_unix, file_episode, episode,
                episode_sort, kind, variant, sidecar_path, resolution, audio_tags, video_codec,
                release_group, missing, added_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?)
             ON CONFLICT (path) DO UPDATE SET
               anilist_id = iif(",
            keeps_place!(),
            ", local_files.anilist_id, excluded.anilist_id),
               group_id = excluded.group_id,
               size_bytes = excluded.size_bytes,
               mtime_unix = excluded.mtime_unix,
               file_episode = excluded.file_episode,
               episode = iif(",
            keeps_place!(),
            ", local_files.episode, excluded.episode),
               episode_sort =
                 iif(",
            keeps_place!(),
            ", local_files.episode_sort, excluded.episode_sort),
               kind = excluded.kind,
               variant = excluded.variant,
               sidecar_path = excluded.sidecar_path,
               resolution = excluded.resolution,
               audio_tags = excluded.audio_tags,
               video_codec = excluded.video_codec,
               release_group = excluded.release_group,
               missing = 0
             RETURNING *",
        ))
        .bind(file.group_id)
        .bind(file.anilist_id.map(|id| i64::from(id.0)))
        .bind(&file.path)
        .bind(size)
        .bind(file.mtime_unix)
        .bind(episode_text)
        .bind(episode_text)
        .bind(episode_sort)
        .bind(file.kind)
        .bind(&file.variant)
        .bind(&file.sidecar_path)
        .bind(&file.resolution)
        .bind(&file.audio_tags)
        .bind(&file.video_codec)
        .bind(&file.release_group)
        .bind(now)
        .fetch_one(writer)
        .await?;
        Ok(row.into())
    }

    pub async fn local_files_for_root(
        &self,
        root_id: i64,
    ) -> Result<Vec<LocalMediaFile>, StorageError> {
        let rows = sqlx::query_as::<_, FileRow>(
            "SELECT f.id, f.group_id, f.anilist_id, f.path, f.size_bytes, f.mtime_unix,
                    f.episode, f.file_episode, f.episode_sort, f.kind, f.variant, f.sidecar_path,
                    f.resolution, f.audio_tags, f.video_codec, f.release_group,
                    f.missing, f.added_at
             FROM local_files f
             JOIN local_groups g ON g.id = f.group_id
             WHERE g.root_id = ?",
        )
        .bind(root_id)
        .fetch_all(self.reader())
        .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn mark_local_file_missing(
        &self,
        file_id: i64,
        missing: bool,
    ) -> Result<(), StorageError> {
        let writer = self.writer()?;
        sqlx::query("UPDATE local_files SET missing = ? WHERE id = ?")
            .bind(missing)
            .bind(file_id)
            .execute(writer)
            .await?;
        Ok(())
    }

    pub async fn local_file_by_id(
        &self,
        file_id: i64,
    ) -> Result<Option<LocalMediaFile>, StorageError> {
        let row = sqlx::query_as::<_, FileRow>("SELECT * FROM local_files WHERE id = ?")
            .bind(file_id)
            .fetch_optional(self.reader())
            .await?;
        Ok(row.map(Into::into))
    }

    pub async fn local_files_for_show(
        &self,
        anilist_id: AnilistId,
    ) -> Result<Vec<LocalMediaFile>, StorageError> {
        let rows = sqlx::query_as::<_, FileRow>(
            "SELECT *
             FROM local_files
             WHERE anilist_id = ? AND missing = 0
             ORDER BY episode_sort ASC, path ASC",
        )
        .bind(i64::from(anilist_id.0))
        .fetch_all(self.reader())
        .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    pub async fn local_files_for_group(
        &self,
        group_id: i64,
    ) -> Result<Vec<LocalMediaFile>, StorageError> {
        let rows = sqlx::query_as::<_, FileRow>(
            "SELECT *
             FROM local_files
             WHERE group_id = ? AND missing = 0
             ORDER BY episode_sort ASC, path ASC",
        )
        .bind(group_id)
        .fetch_all(self.reader())
        .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// Deletes rows in `local_files` previously marked as missing from disk.
    pub async fn purge_missing_local_files(&self) -> Result<u64, StorageError> {
        let writer = self.writer()?;
        let res = sqlx::query("DELETE FROM local_files WHERE missing = 1")
            .execute(writer)
            .await?;
        Ok(res.rows_affected())
    }

    /// Returns a map of `AnilistId -> LocalAvailability` for all matched local shows.
    pub async fn local_availability_map(
        &self,
    ) -> Result<HashMap<AnilistId, LocalAvailability>, StorageError> {
        let rows = sqlx::query_as::<_, AvailRow>(
            "SELECT anilist_id, kind, episode, size_bytes, added_at, missing
             FROM local_files
             WHERE anilist_id IS NOT NULL",
        )
        .fetch_all(self.reader())
        .await?;
        Ok(availability(rows))
    }

    /// The same for some shows only.
    pub async fn local_availability_of(
        &self,
        ids: &[AnilistId],
    ) -> Result<HashMap<AnilistId, LocalAvailability>, StorageError> {
        let rows = sqlx::query_as::<_, AvailRow>(
            "SELECT anilist_id, kind, episode, size_bytes, added_at, missing
             FROM local_files
             WHERE anilist_id IN (SELECT value FROM json_each(?))",
        )
        .bind(id_list(ids))
        .fetch_all(self.reader())
        .await?;
        Ok(availability(rows))
    }

    /// Every show with a file that is there, the one whose file was added last first.
    pub async fn shows_on_disk(&self) -> Result<Vec<AnilistId>, StorageError> {
        let ids: Vec<u32> = sqlx::query_scalar(concat!(
            "SELECT anilist_id FROM local_files
             WHERE anilist_id IS NOT NULL AND NOT missing AND ",
            not_flagged!("anilist_id"),
            " GROUP BY anilist_id ORDER BY max(added_at) DESC, anilist_id"
        ))
        .fetch_all(self.reader())
        .await?;
        Ok(ids.into_iter().map(AnilistId).collect())
    }

    /// What the files of each show are like. One of which nothing is there is left out.
    pub async fn local_makeup(&self) -> Result<HashMap<AnilistId, LocalMakeup>, StorageError> {
        let rows: Vec<(u32, i64, Option<String>, bool, i64)> = sqlx::query_as(
            "SELECT f.anilist_id, g.root_id, f.resolution,
                    coalesce(f.audio_tags LIKE '%dual%', 0), sum(f.size_bytes)
             FROM local_files AS f JOIN local_groups AS g ON g.id = f.group_id
             WHERE f.anilist_id IS NOT NULL AND NOT f.missing
             GROUP BY 1, 2, 3, 4 ORDER BY 1, 2, 3",
        )
        .fetch_all(self.reader())
        .await?;
        let mut shows: HashMap<AnilistId, LocalMakeup> = HashMap::new();
        for (id, root_id, resolution, dual_audio, bytes) in rows {
            let show = shows.entry(AnilistId(id)).or_default();
            match show
                .folders
                .iter_mut()
                .find(|share| share.root_id == root_id)
            {
                Some(share) => share.bytes += bytes,
                None => show.folders.push(FolderShare { root_id, bytes }),
            }
            if let Some(resolution) = resolution
                && !show.resolutions.contains(&resolution)
            {
                show.resolutions.push(resolution);
            }
            show.dual_audio |= dual_audio;
        }
        Ok(shows)
    }

    /// The episodes of these shows that have a file, with the first one of each. A film has none
    /// by number and counts as its first.
    pub async fn episodes_on_disk(
        &self,
        ids: &[AnilistId],
    ) -> Result<HashMap<(AnilistId, EpisodeNumber), i64>, StorageError> {
        let rows: Vec<(u32, String, i64)> = sqlx::query_as(
            "SELECT anilist_id, coalesce(episode, '1'), min(id) FROM local_files
             WHERE anilist_id IN (SELECT value FROM json_each(?))
               AND NOT missing AND kind <> 'extra'
             GROUP BY 1, 2",
        )
        .bind(id_list(ids))
        .fetch_all(self.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, episode, file)| ((AnilistId(id), EpisodeNumber(episode)), file))
            .collect())
    }

    /// Returns whether a desktop notification has already been sent for `(anilist_id, episode)`.
    pub async fn was_episode_notified(
        &self,
        anilist_id: AnilistId,
        episode: &str,
    ) -> Result<bool, StorageError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM notified_episodes WHERE anilist_id = ? AND episode = ?",
        )
        .bind(i64::from(anilist_id.0))
        .bind(episode)
        .fetch_one(self.reader())
        .await?;
        Ok(count > 0)
    }

    /// Records that a desktop notification was sent for `(anilist_id, episode)`.
    pub async fn mark_episode_notified(
        &self,
        anilist_id: AnilistId,
        episode: &str,
        now: i64,
    ) -> Result<(), StorageError> {
        let writer = self.writer()?;
        sqlx::query(
            "INSERT INTO notified_episodes (anilist_id, episode, notified_at)
             VALUES (?, ?, ?)
             ON CONFLICT (anilist_id, episode) DO NOTHING",
        )
        .bind(i64::from(anilist_id.0))
        .bind(episode)
        .bind(now)
        .execute(writer)
        .await?;
        Ok(())
    }
}

#[derive(FromRow)]
struct AvailRow {
    anilist_id: i64,
    kind: MediaFileKind,
    episode: Option<String>,
    size_bytes: i64,
    added_at: i64,
    missing: bool,
}

/// What there is of each show. One of which every file is missing is left out.
fn availability(rows: Vec<AvailRow>) -> HashMap<AnilistId, LocalAvailability> {
    let mut seen_eps: HashMap<AnilistId, HashSet<String>> = HashMap::new();
    let mut map: HashMap<AnilistId, LocalAvailability> = HashMap::new();
    for row in rows {
        let Ok(raw_id) = u32::try_from(row.anilist_id) else {
            continue;
        };
        let id = AnilistId(raw_id);
        let entry = map.entry(id).or_default();
        if row.missing {
            entry.missing_count += 1;
            continue;
        }
        entry.has_files = true;
        entry.last_added_at = entry.last_added_at.max(row.added_at);
        entry.total_bytes = entry
            .total_bytes
            .saturating_add(u64::try_from(row.size_bytes).unwrap_or(0));
        match row.kind {
            MediaFileKind::Movie => entry.movie_count += 1,
            MediaFileKind::Extra => entry.extra_count += 1,
            MediaFileKind::Episode | MediaFileKind::Ova | MediaFileKind::Special => {
                if let Some(ep) = row.episode {
                    if seen_eps.entry(id).or_default().insert(ep) {
                        entry.episode_count += 1;
                    }
                } else {
                    entry.episode_count += 1;
                }
            }
        }
    }
    map.retain(|_, avail| avail.has_files);
    map
}
