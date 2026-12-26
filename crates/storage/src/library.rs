// SPDX-License-Identifier: GPL-3.0-or-later

//! The watchlist and the rules that keep it in step with what is watched
//! (docs/07-data-and-storage.md, Rules the schema cannot express).

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqliteConnection};
use ts_rs::TS;

use crate::progress::{put_mark, remove_mark};
use crate::settings::Settings;
use crate::{Database, StorageError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum LibraryStatus {
    Watching,
    Planning,
    Completed,
    Paused,
    Dropped,
}

/// A row of `library_entries`.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct LibraryEntry {
    pub status: LibraryStatus,
    /// The number trackers show, not a count of rows.
    pub progress: u32,
    /// 0 to 100.
    pub score: Option<u32>,
    /// ISO date.
    pub started_on: Option<String>,
    pub finished_on: Option<String>,
    pub rewatches: u32,
    pub notes: Option<String>,
    pub created_at: i64,
    /// The last change made here, not on a tracker.
    pub updated_at: i64,
}

/// The settings that decide what a watched episode does to the watchlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LibraryRules {
    pub auto_add: bool,
    pub auto_complete: bool,
}

impl From<&Settings> for LibraryRules {
    fn from(settings: &Settings) -> Self {
        Self {
            auto_add: settings.library_auto_add,
            auto_complete: settings.library_auto_complete,
        }
    }
}

impl Database {
    pub async fn library_entry(&self, id: AnilistId) -> Result<Option<LibraryEntry>, StorageError> {
        let mut reader = self.reader().acquire().await?;
        Ok(entry(&mut reader, id).await?)
    }

    /// The shows on the Planning list of which nothing was watched, the last changed first.
    pub async fn planned_shows(&self) -> Result<Vec<AnilistId>, StorageError> {
        let ids: Vec<u32> = sqlx::query_scalar(
            "SELECT l.anilist_id FROM library_entries AS l
             WHERE l.status = 'planning' AND l.progress = 0
               AND NOT EXISTS (SELECT 1 FROM watch_progress AS p
                               WHERE p.anilist_id = l.anilist_id
                                 AND (p.watched OR p.position_s > 0))
             ORDER BY l.updated_at DESC, l.anilist_id",
        )
        .fetch_all(self.reader())
        .await?;
        Ok(ids.into_iter().map(AnilistId).collect())
    }

    /// Puts a show on a list, or on another one. A new entry counts the episodes that were
    /// watched before it.
    pub async fn set_library_status(
        &self,
        id: AnilistId,
        status: LibraryStatus,
        now: i64,
    ) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        match entry(&mut transaction, id).await? {
            Some(old) if old.status == status => {}
            Some(old) => {
                let new = LibraryEntry { status, ..old };
                put_entry(&mut transaction, id, &new, now).await?;
            }
            None => {
                let progress = counted_on(&mut transaction, id, 0).await?;
                let new = LibraryEntry {
                    progress,
                    ..new_entry(status, now)
                };
                put_entry(&mut transaction, id, &new, now).await?;
            }
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Takes a show off the watchlist. What was watched of it stays, unless the user wants that
    /// forgotten too. The history keeps its rows in both cases.
    pub async fn remove_from_library(
        &self,
        id: AnilistId,
        forget_progress: bool,
    ) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        sqlx::query("DELETE FROM library_entries WHERE anilist_id = ?")
            .bind(id.0)
            .execute(&mut *transaction)
            .await?;
        if forget_progress {
            for sql in [
                "DELETE FROM watch_progress WHERE anilist_id = ?",
                "DELETE FROM continue_hidden WHERE anilist_id = ?",
            ] {
                sqlx::query(sql)
                    .bind(id.0)
                    .execute(&mut *transaction)
                    .await?;
            }
        }
        transaction.commit().await?;
        Ok(())
    }

    /// An episode was watched to its end. Marks it and brings the watchlist in step. Whether
    /// that changed anything: a second time keeps the time of the first mark.
    pub async fn mark_watched(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        mode: Mode,
        rules: LibraryRules,
        now: i64,
    ) -> Result<bool, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let marked = put_mark(&mut transaction, id, episode, Some(mode), now).await?;
        let counts = marked && is_counted(episode);
        let listed = on_watched(&mut transaction, id, counts, rules, now).await?;
        transaction.commit().await?;
        Ok(marked || listed)
    }

    /// Marks set or taken away by hand. A mark taken away also takes the position, which is of
    /// an episode that was over. Whether anything changed.
    pub async fn set_watched(
        &self,
        id: AnilistId,
        episodes: &[EpisodeNumber],
        watched: bool,
        rules: LibraryRules,
        now: i64,
    ) -> Result<bool, StorageError> {
        if episodes.is_empty() {
            return Ok(false);
        }
        let mut transaction = self.writer()?.begin().await?;
        let mut changed = false;
        let mut counts = false;
        for episode in episodes {
            let one = if watched {
                put_mark(&mut transaction, id, episode, None, now).await?
            } else {
                remove_mark(&mut transaction, id, episode, now).await?
            };
            changed |= one;
            counts |= one && is_counted(episode);
        }
        changed |= if watched {
            on_watched(&mut transaction, id, counts, rules, now).await?
        } else {
            on_unwatched(&mut transaction, id, episodes, now).await?
        };
        transaction.commit().await?;
        Ok(changed)
    }
}

/// Whether trackers count it: a whole number from 1.
fn is_counted(episode: &EpisodeNumber) -> bool {
    let number = episode.sort_value();
    number.fract() == 0.0 && (1.0..=f64::from(u32::MAX)).contains(&number)
}

/// The automatic changes. `dropped` stays, whatever is watched. `newly_counted` says whether an
/// episode that counts was not marked before.
async fn on_watched(
    connection: &mut SqliteConnection,
    id: AnilistId,
    newly_counted: bool,
    rules: LibraryRules,
    now: i64,
) -> Result<bool, StorageError> {
    let old = entry(connection, id).await?;
    let mut new = match &old {
        Some(old) => old.clone(),
        None if rules.auto_add => LibraryEntry {
            started_on: Some(day_of(connection, now).await?),
            ..new_entry(LibraryStatus::Watching, now)
        },
        None => return Ok(false),
    };

    if new.status == LibraryStatus::Planning && new.started_on.is_none() {
        new.started_on = Some(day_of(connection, now).await?);
    }
    if matches!(new.status, LibraryStatus::Planning | LibraryStatus::Paused) {
        new.status = LibraryStatus::Watching;
    }

    let before = new.progress;
    new.progress = counted_on(connection, id, before).await?;
    // Only an episode that brought the count there: old marks that a new entry counts say
    // nothing about today, and a finished show that the user put back to `watching` is being
    // watched again.
    if rules.auto_complete
        && newly_counted
        && new.progress > before
        && new.status == LibraryStatus::Watching
        && is_complete(connection, id, new.progress).await? == Some(true)
    {
        new.status = LibraryStatus::Completed;
        new.finished_on = Some(day_of(connection, now).await?);
    }

    if old.as_ref() == Some(&new) {
        return Ok(false);
    }
    put_entry(connection, id, &new, now).await?;
    Ok(true)
}

/// The count falls only when its own episode is taken away: trackers count to the highest one,
/// also over a gap. It then falls over every episode known not to be watched, so the order in
/// which marks are taken away makes no difference.
async fn on_unwatched(
    connection: &mut SqliteConnection,
    id: AnilistId,
    episodes: &[EpisodeNumber],
    now: i64,
) -> Result<bool, StorageError> {
    let Some(old) = entry(connection, id).await? else {
        return Ok(false);
    };
    let mut gone: Vec<f64> = episodes.iter().map(EpisodeNumber::sort_value).collect();
    if !gone.contains(&f64::from(old.progress)) {
        return Ok(false);
    }
    // A number without a row stops the fall: it can be counted by a tracker.
    let unwatched: Vec<f64> = sqlx::query_scalar(
        "SELECT episode_sort FROM watch_progress WHERE anilist_id = ? AND watched = 0",
    )
    .bind(id.0)
    .fetch_all(&mut *connection)
    .await?;
    gone.extend(unwatched);
    let mut progress = old.progress;
    while progress > 0 && gone.contains(&f64::from(progress)) {
        progress -= 1;
    }
    if progress == old.progress {
        return Ok(false);
    }
    put_entry(connection, id, &LibraryEntry { progress, ..old }, now).await?;
    Ok(true)
}

/// Counts on from `progress` over the whole-numbered episodes that are watched, up to the first
/// gap. An episode such as 12.5 neither counts nor is a gap.
pub(crate) async fn counted_on(
    connection: &mut SqliteConnection,
    id: AnilistId,
    mut progress: u32,
) -> Result<u32, sqlx::Error> {
    let watched: Vec<f64> = sqlx::query_scalar(
        "SELECT episode_sort FROM watch_progress
         WHERE anilist_id = ? AND watched = 1 AND episode_sort > ? ORDER BY episode_sort",
    )
    .bind(id.0)
    .bind(progress)
    .fetch_all(connection)
    .await?;
    for number in watched {
        let next = progress.saturating_add(1);
        if number == f64::from(next) {
            progress = next;
        } else if number > f64::from(next) {
            break;
        }
    }
    Ok(progress)
}

/// Whether `progress` is all of the show, which has to be over for that. None when AniList has
/// not said enough to tell.
pub(crate) async fn is_complete(
    connection: &mut SqliteConnection,
    id: AnilistId,
    progress: u32,
) -> Result<Option<bool>, sqlx::Error> {
    let show: Option<(Option<String>, Option<u32>)> =
        sqlx::query_as("SELECT status, episodes_total FROM shows WHERE anilist_id = ?")
            .bind(id.0)
            .fetch_optional(connection)
            .await?;
    Ok(match show {
        Some((Some(status), total)) if status == "FINISHED" => total.map(|total| progress >= total),
        Some((Some(_), _)) => Some(false),
        _ => None,
    })
}

/// The user's own day at a time, not the one of UTC.
pub(crate) async fn day_of(
    connection: &mut SqliteConnection,
    time: i64,
) -> Result<String, sqlx::Error> {
    sqlx::query_scalar("SELECT date(?, 'unixepoch', 'localtime')")
        .bind(time)
        .fetch_one(connection)
        .await
}

fn new_entry(status: LibraryStatus, now: i64) -> LibraryEntry {
    LibraryEntry {
        status,
        progress: 0,
        score: None,
        started_on: None,
        finished_on: None,
        rewatches: 0,
        notes: None,
        created_at: now,
        updated_at: now,
    }
}

pub(crate) async fn entry(
    connection: &mut SqliteConnection,
    id: AnilistId,
) -> Result<Option<LibraryEntry>, sqlx::Error> {
    sqlx::query_as("SELECT * FROM library_entries WHERE anilist_id = ?")
        .bind(id.0)
        .fetch_optional(connection)
        .await
}

/// Writes an entry as changed here and now.
pub(crate) async fn put_entry(
    connection: &mut SqliteConnection,
    id: AnilistId,
    entry: &LibraryEntry,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT OR REPLACE INTO library_entries
           (anilist_id, status, progress, score, started_on, finished_on, rewatches, notes,
            created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id.0)
    .bind(entry.status)
    .bind(entry.progress)
    .bind(entry.score)
    .bind(&entry.started_on)
    .bind(&entry.finished_on)
    .bind(entry.rewatches)
    .bind(&entry.notes)
    .bind(entry.created_at)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}
