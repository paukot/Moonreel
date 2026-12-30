// SPDX-License-Identifier: GPL-3.0-or-later

//! The watchlist and the rules that keep it in step with what is watched
//! (docs/07-data-and-storage.md, Rules the schema cannot express).

use std::collections::{BTreeSet, HashMap};

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteRow;
use sqlx::{FromRow, Row, SqliteConnection};
use ts_rs::TS;

use serde_json::json;

use crate::collections;
use crate::progress::{put_mark, remove_mark};
use crate::settings::Settings;
use crate::shows::{id_list, not_flagged};
use crate::{Database, StorageError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, sqlx::Type)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum LibraryStatus {
    Watching,
    /// A show that was completed and is being watched again.
    Rewatching,
    Planning,
    Completed,
    Paused,
    Dropped,
}

impl LibraryStatus {
    pub const ALL: [Self; 6] = [
        Self::Watching,
        Self::Rewatching,
        Self::Planning,
        Self::Completed,
        Self::Paused,
        Self::Dropped,
    ];
}

/// The highest priority there is. 0 is none.
pub const HIGHEST_PRIORITY: u32 = 2;
/// The most episodes of one show that are believed.
pub(crate) const MOST_EPISODES: u32 = 100_000;
pub(crate) const MOST_REWATCHES: u32 = 1_000_000;
/// In bytes. Far above what anyone writes.
pub(crate) const LONGEST_NOTES: usize = 1024 * 1024;
/// Of a tag and of a collection, in bytes.
pub(crate) const LONGEST_NAME: usize = 1024;

/// A row of `library_entries`, and the collections the show is in.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// Whether only the user sees the entry on AniList.
    pub private: bool,
    /// Whether AniList shows it only in the custom lists.
    pub hidden_from_status_lists: bool,
    /// 0 to [`HIGHEST_PRIORITY`].
    pub priority: u32,
    /// Sorted, each once.
    pub tags: Vec<String>,
    /// The names of the collections, sorted.
    pub collections: Vec<String>,
    pub created_at: i64,
    /// The last change made here, not on a tracker.
    pub updated_at: i64,
}

/// The columns that [`LibraryEntry`] is read from, of a `library_entries AS l`.
macro_rules! entry_columns {
    () => {
        "l.*, (SELECT json_group_array(c.name) FROM collection_entries AS e
               JOIN collections AS c ON c.id = e.collection_id
               WHERE e.anilist_id = l.anilist_id) AS collections"
    };
}
pub(crate) use entry_columns;

impl FromRow<'_, SqliteRow> for LibraryEntry {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        let names = |column: &str| {
            let names: String = row.try_get(column)?;
            let names = serde_json::from_str(&names);
            names
                .map(sorted)
                .map_err(|error| sqlx::Error::Decode(error.into()))
        };
        Ok(Self {
            status: row.try_get("status")?,
            progress: row.try_get("progress")?,
            score: row.try_get("score")?,
            started_on: row.try_get("started_on")?,
            finished_on: row.try_get("finished_on")?,
            rewatches: row.try_get("rewatches")?,
            notes: row.try_get("notes")?,
            private: row.try_get("private")?,
            hidden_from_status_lists: row.try_get("hidden_from_status_lists")?,
            priority: row.try_get("priority")?,
            tags: names("tags")?,
            collections: names("collections")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

/// Names without a gap around them, sorted and each once.
pub fn sorted(names: Vec<String>) -> Vec<String> {
    let names = names.into_iter().map(|name| name.trim().to_owned());
    let names: BTreeSet<String> = names.filter(|name| !name.is_empty()).collect();
    names.into_iter().collect()
}

/// What the user changes of a show on a list. A field that is left out stays as it is, and
/// null takes its value away.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct LibraryPatch {
    #[serde(default)]
    #[ts(optional)]
    pub status: Option<LibraryStatus>,
    /// The episodes up to here become watched, and those after it not.
    #[serde(default)]
    #[ts(optional)]
    pub progress: Option<u32>,
    /// 0 to 100.
    #[serde(default, with = "present")]
    #[ts(as = "Option<Option<u32>>", optional)]
    pub score: Option<Option<u32>>,
    /// ISO date.
    #[serde(default, with = "present")]
    #[ts(as = "Option<Option<String>>", optional)]
    pub started_on: Option<Option<String>>,
    #[serde(default, with = "present")]
    #[ts(as = "Option<Option<String>>", optional)]
    pub finished_on: Option<Option<String>>,
    #[serde(default)]
    #[ts(optional)]
    pub rewatches: Option<u32>,
    #[serde(default, with = "present")]
    #[ts(as = "Option<Option<String>>", optional)]
    pub notes: Option<Option<String>>,
    #[serde(default)]
    #[ts(optional)]
    pub private: Option<bool>,
    #[serde(default)]
    #[ts(optional)]
    pub hidden_from_status_lists: Option<bool>,
    /// 0 to 2.
    #[serde(default)]
    #[ts(optional)]
    pub priority: Option<u32>,
    #[serde(default)]
    #[ts(optional)]
    pub tags: Option<Vec<String>>,
    /// The names of all collections the show is to be in. One that is missing is made.
    #[serde(default)]
    #[ts(optional)]
    pub collections: Option<Vec<String>>,
}

impl LibraryPatch {
    /// The field that says something impossible.
    fn wrong_field(&self) -> Option<&'static str> {
        let too_long = |names: &Option<Vec<String>>| {
            let mut names = names.iter().flatten();
            names.any(|name| name.len() > LONGEST_NAME)
        };
        let notes = self.notes.iter().flatten();
        [
            (
                "score",
                self.score.flatten().is_some_and(|score| score > 100),
            ),
            (
                "progress",
                self.progress.is_some_and(|count| count > MOST_EPISODES),
            ),
            (
                "rewatches",
                self.rewatches.is_some_and(|count| count > MOST_REWATCHES),
            ),
            (
                "priority",
                self.priority.is_some_and(|value| value > HIGHEST_PRIORITY),
            ),
            (
                "notes",
                notes.into_iter().any(|text| text.len() > LONGEST_NOTES),
            ),
            ("tags", too_long(&self.tags)),
            ("collections", too_long(&self.collections)),
        ]
        .into_iter()
        .find_map(|(field, wrong)| wrong.then_some(field))
    }
}

/// What marking an episode did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Marked {
    pub changed: bool,
    /// The show came to its end with it.
    pub finished: bool,
}

/// Tells a field that is there, also as null, from one that is left out.
mod present {
    use serde::{Deserialize, Deserializer};

    pub fn deserialize<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
    where
        T: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        Option::deserialize(deserializer).map(Some)
    }
}

/// How many shows are on each list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LibraryCounts {
    pub watching: u32,
    pub rewatching: u32,
    pub planning: u32,
    pub completed: u32,
    pub paused: u32,
    pub dropped: u32,
}

/// A show on a list, with what the list is sorted by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedEntry {
    pub anilist_id: AnilistId,
    pub entry: LibraryEntry,
    /// When an episode of it was last played or marked.
    pub last_watched_at: Option<i64>,
}

/// One list, the show added last first, and the size of every list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryRows {
    pub counts: LibraryCounts,
    pub entries: Vec<ListedEntry>,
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
        let ids: Vec<u32> = sqlx::query_scalar(concat!(
            "SELECT l.anilist_id FROM library_entries AS l
                 WHERE l.status = 'planning' AND l.progress = 0
                   AND NOT EXISTS (SELECT 1 FROM watch_progress AS p
                                   WHERE p.anilist_id = l.anilist_id
                                     AND (p.watched OR p.position_s > 0))
                   AND ",
            not_flagged!("l.anilist_id"),
            " ORDER BY l.updated_at DESC, l.anilist_id"
        ))
        .fetch_all(self.reader())
        .await?;
        Ok(ids.into_iter().map(AnilistId).collect())
    }

    /// The list each of these shows is on. One that is on none is missing.
    pub async fn library_statuses(
        &self,
        ids: &[AnilistId],
    ) -> Result<HashMap<AnilistId, LibraryStatus>, StorageError> {
        let rows: Vec<(u32, LibraryStatus)> = sqlx::query_as(
            "SELECT anilist_id, status FROM library_entries
             WHERE anilist_id IN (SELECT value FROM json_each(?))",
        )
        .bind(id_list(ids))
        .fetch_all(self.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, status)| (AnilistId(id), status))
            .collect())
    }

    /// How many episodes of each of these shows were watched, by the marks or by the list,
    /// whichever says more: a tracker brings a number without the marks.
    pub async fn watched_counts(
        &self,
        ids: &[AnilistId],
    ) -> Result<HashMap<AnilistId, u32>, StorageError> {
        let rows: Vec<(u32, u32)> = sqlx::query_as(
            "SELECT j.value, max(
                      (SELECT count(*) FROM watch_progress
                       WHERE anilist_id = j.value AND watched),
                      coalesce((SELECT progress FROM library_entries
                                WHERE anilist_id = j.value), 0))
             FROM (SELECT DISTINCT value FROM json_each(?)) AS j",
        )
        .bind(id_list(ids))
        .fetch_all(self.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, watched)| (AnilistId(id), watched))
            .collect())
    }

    /// Every show that is on one of these lists, the last changed first.
    pub async fn shows_on(
        &self,
        statuses: &[LibraryStatus],
    ) -> Result<Vec<AnilistId>, StorageError> {
        let ids: Vec<u32> = sqlx::query_scalar(concat!(
            "SELECT anilist_id FROM library_entries
             WHERE status IN (SELECT value FROM json_each(?)) AND ",
            not_flagged!("anilist_id"),
            " ORDER BY updated_at DESC, anilist_id"
        ))
        .bind(serde_json::json!(statuses).to_string())
        .fetch_all(self.reader())
        .await?;
        Ok(ids.into_iter().map(AnilistId).collect())
    }

    /// Completed shows of which nothing was watched since `before`: the best scored first, and
    /// among equals the one watched longest ago.
    pub async fn shows_to_rewatch(
        &self,
        before: i64,
        count: u32,
    ) -> Result<Vec<AnilistId>, StorageError> {
        let ids: Vec<u32> = sqlx::query_scalar(concat!(
            "SELECT l.anilist_id FROM library_entries AS l
             LEFT JOIN (SELECT anilist_id, max(updated_at) AS last_at FROM watch_progress
                        GROUP BY anilist_id) AS p ON p.anilist_id = l.anilist_id
             WHERE l.status = 'completed' AND coalesce(p.last_at, 0) < ? AND ",
            not_flagged!("l.anilist_id"),
            " ORDER BY coalesce(l.score, 0) DESC, coalesce(p.last_at, 0), l.anilist_id LIMIT ?"
        ))
        .bind(before)
        .bind(count)
        .fetch_all(self.reader())
        .await?;
        Ok(ids.into_iter().map(AnilistId).collect())
    }

    /// The finished shows that were scored highest, those finished last before others of that
    /// score.
    pub async fn best_finished_shows(&self, count: u32) -> Result<Vec<AnilistId>, StorageError> {
        let ids: Vec<u32> = sqlx::query_scalar(concat!(
            "SELECT anilist_id FROM library_entries WHERE status = 'completed' AND ",
            not_flagged!("anilist_id"),
            " ORDER BY coalesce(score, 0) DESC, coalesce(finished_on, '') DESC, anilist_id LIMIT ?"
        ))
        .bind(count)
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
        let patch = LibraryPatch {
            status: Some(status),
            ..LibraryPatch::default()
        };
        self.change_library_entry(id, &patch, now).await?;
        Ok(())
    }

    /// Changes an entry as the user says it. Only a status makes a new one. Whether anything
    /// changed: the time of the last change is kept for a real one.
    ///
    /// A show that is to be watched again begins at its first episode, unless the patch says
    /// where it stands.
    pub async fn change_library_entry(
        &self,
        id: AnilistId,
        patch: &LibraryPatch,
        now: i64,
    ) -> Result<bool, StorageError> {
        if let Some(field) = patch.wrong_field() {
            return Err(StorageError::InvalidEntry { field });
        }
        let mut transaction = self.writer()?.begin().await?;
        for (field, date) in [
            ("started_on", &patch.started_on),
            ("finished_on", &patch.finished_on),
        ] {
            if let Some(Some(date)) = date
                && !is_date(&mut transaction, date).await?
            {
                return Err(StorageError::InvalidEntry { field });
            }
        }
        let old = entry(&mut transaction, id).await?;
        let mut new = match (&old, patch.status) {
            (Some(old), status) => LibraryEntry {
                status: status.unwrap_or(old.status),
                ..old.clone()
            },
            (None, Some(status)) => LibraryEntry {
                progress: counted_on(&mut transaction, id, 0).await?,
                ..new_entry(status, now)
            },
            (None, None) => return Ok(false),
        };
        let begins_again = new.status == LibraryStatus::Rewatching
            && old
                .as_ref()
                .is_some_and(|old| old.status != LibraryStatus::Rewatching);
        if let Some(progress) = patch.progress.or(begins_again.then_some(0)) {
            match &old {
                // The marks of a show that was on no list stay, whatever its count is to be.
                None => new.progress = counted_on(&mut transaction, id, progress).await?,
                Some(old) => {
                    if progress < old.progress || begins_again {
                        take_marks_above(&mut transaction, id, progress).await?;
                    }
                    new.progress = progress;
                }
            }
            for number in 1..=progress {
                let episode = EpisodeNumber(number.to_string());
                put_mark(&mut transaction, id, &episode, None, now).await?;
            }
        }
        if let Some(score) = patch.score {
            new.score = score;
        }
        if let Some(date) = &patch.started_on {
            new.started_on.clone_from(date);
        }
        if let Some(date) = &patch.finished_on {
            new.finished_on.clone_from(date);
        }
        if let Some(rewatches) = patch.rewatches {
            new.rewatches = rewatches;
        }
        if let Some(notes) = &patch.notes {
            new.notes = notes.clone().filter(|notes| !notes.trim().is_empty());
        }
        if let Some(private) = patch.private {
            new.private = private;
        }
        if let Some(hidden) = patch.hidden_from_status_lists {
            new.hidden_from_status_lists = hidden;
        }
        if let Some(priority) = patch.priority {
            new.priority = priority;
        }
        if let Some(tags) = &patch.tags {
            new.tags = sorted(tags.clone());
        }
        if let Some(collections) = &patch.collections {
            new.collections = sorted(collections.clone());
        }
        if old.as_ref() == Some(&new) {
            return Ok(false);
        }
        put_entry(&mut transaction, id, &new, now).await?;
        transaction.commit().await?;
        Ok(true)
    }

    /// The shows of one list, and how many each list has.
    pub async fn library_list(&self, status: LibraryStatus) -> Result<LibraryRows, StorageError> {
        self.listed(Some(status), None).await
    }

    /// The same of one collection.
    pub async fn collection_list(&self, name: &str) -> Result<LibraryRows, StorageError> {
        self.listed(None, Some(name)).await
    }

    async fn listed(
        &self,
        status: Option<LibraryStatus>,
        collection: Option<&str>,
    ) -> Result<LibraryRows, StorageError> {
        // One state of the database for both.
        let mut reader = self.reader().begin().await?;
        let mut counts = LibraryCounts::default();
        let counted: Vec<(LibraryStatus, u32)> = sqlx::query_as(concat!(
            "SELECT status, count(*) FROM library_entries WHERE ",
            not_flagged!("anilist_id"),
            " GROUP BY status"
        ))
        .fetch_all(&mut *reader)
        .await?;
        for (status, count) in counted {
            *match status {
                LibraryStatus::Watching => &mut counts.watching,
                LibraryStatus::Rewatching => &mut counts.rewatching,
                LibraryStatus::Planning => &mut counts.planning,
                LibraryStatus::Completed => &mut counts.completed,
                LibraryStatus::Paused => &mut counts.paused,
                LibraryStatus::Dropped => &mut counts.dropped,
            } = count;
        }
        let rows = sqlx::query(concat!(
            "SELECT ",
            entry_columns!(),
            ", (SELECT max(p.updated_at) FROM watch_progress AS p
                          WHERE p.anilist_id = l.anilist_id
                            AND (p.watched OR p.position_s > 0)) AS last_watched_at
             FROM library_entries AS l
             WHERE (l.status = ?1 OR EXISTS (
                      SELECT 1 FROM collection_entries AS e
                      JOIN collections AS c ON c.id = e.collection_id
                      WHERE e.anilist_id = l.anilist_id AND c.name = ?2)) AND ",
            not_flagged!("l.anilist_id"),
            " ORDER BY l.created_at DESC, l.anilist_id"
        ))
        .bind(status)
        .bind(collection)
        .fetch_all(&mut *reader)
        .await?;
        let entries = rows
            .iter()
            .map(|row| {
                Ok(ListedEntry {
                    anilist_id: AnilistId(row.try_get("anilist_id")?),
                    entry: LibraryEntry::from_row(row)?,
                    last_watched_at: row.try_get("last_watched_at")?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()?;
        Ok(LibraryRows { counts, entries })
    }

    /// Takes a show off the watchlist. What was watched of it stays, unless the user wants that
    /// forgotten too. The history keeps its rows in both cases.
    pub async fn remove_from_library(
        &self,
        id: AnilistId,
        forget_progress: bool,
    ) -> Result<(), StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        delete_entry(&mut transaction, id).await?;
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

    /// An episode was watched to its end. Marks it and brings the watchlist in step. A second
    /// time keeps the time of the first mark.
    pub async fn mark_watched(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        mode: Mode,
        rules: LibraryRules,
        now: i64,
    ) -> Result<Marked, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let marked = put_mark(&mut transaction, id, episode, Some(mode), now).await?;
        let counts = marked && is_counted(episode);
        let listed = on_watched(&mut transaction, id, counts, rules, now).await?;
        transaction.commit().await?;
        Ok(Marked {
            changed: marked || listed.changed,
            finished: listed.finished,
        })
    }

    /// Marks set or taken away by hand. A mark taken away also takes the position, which is of
    /// an episode that was over.
    pub async fn set_watched(
        &self,
        id: AnilistId,
        episodes: &[EpisodeNumber],
        watched: bool,
        rules: LibraryRules,
        now: i64,
    ) -> Result<Marked, StorageError> {
        if episodes.is_empty() {
            return Ok(Marked::default());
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
        let listed = if watched {
            on_watched(&mut transaction, id, counts, rules, now).await?
        } else {
            Marked {
                changed: on_unwatched(&mut transaction, id, episodes, now).await?,
                finished: false,
            }
        };
        transaction.commit().await?;
        Ok(Marked {
            changed: changed || listed.changed,
            finished: listed.finished,
        })
    }
}

/// Takes the marks of the episodes after `progress` away. Where one was left is kept, and so
/// is when it was last played.
async fn take_marks_above(
    connection: &mut SqliteConnection,
    id: AnilistId,
    progress: u32,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE watch_progress SET watched = 0, watched_at = NULL
         WHERE anilist_id = ? AND watched = 1 AND episode_sort > ?",
    )
    .bind(id.0)
    .bind(progress)
    .execute(connection)
    .await?;
    Ok(())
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
) -> Result<Marked, StorageError> {
    let old = entry(connection, id).await?;
    let mut new = match &old {
        Some(old) => old.clone(),
        None if rules.auto_add => LibraryEntry {
            started_on: Some(day_of(connection, now).await?),
            ..new_entry(LibraryStatus::Watching, now)
        },
        None => return Ok(Marked::default()),
    };

    let is_first = newly_counted && new.progress == 0 && new.status == LibraryStatus::Watching;
    if (new.status == LibraryStatus::Planning || is_first) && new.started_on.is_none() {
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
    let finished = rules.auto_complete
        && newly_counted
        && new.progress > before
        && matches!(
            new.status,
            LibraryStatus::Watching | LibraryStatus::Rewatching
        )
        && is_complete(connection, id, new.progress).await? == Some(true);
    if finished {
        let again = new.status == LibraryStatus::Rewatching;
        if again {
            new.rewatches = new.rewatches.saturating_add(1);
        }
        // The dates are those of the first time.
        if !again || new.finished_on.is_none() {
            new.finished_on = Some(day_of(connection, now).await?);
        }
        new.status = LibraryStatus::Completed;
    }

    if old.as_ref() == Some(&new) {
        return Ok(Marked::default());
    }
    put_entry(connection, id, &new, now).await?;
    Ok(Marked {
        changed: true,
        finished,
    })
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

/// Two entries of one show as one, as a change of its ID and an import of a library need it.
/// The first one says what both say differently; what it does not say comes from the other.
pub(crate) fn merged(first: LibraryEntry, other: LibraryEntry) -> LibraryEntry {
    LibraryEntry {
        status: first.status,
        progress: first.progress.max(other.progress),
        score: first.score.or(other.score),
        // Text, but ISO dates sort like dates.
        started_on: match (first.started_on, other.started_on) {
            (Some(one), Some(two)) => Some(one.min(two)),
            (one, two) => one.or(two),
        },
        finished_on: first.finished_on.or(other.finished_on),
        rewatches: first.rewatches.max(other.rewatches),
        notes: match (first.notes, other.notes) {
            (Some(one), Some(two)) => Some(joined(one, two)),
            (one, two) => one.or(two),
        },
        private: first.private || other.private,
        hidden_from_status_lists: first.hidden_from_status_lists,
        priority: first.priority.max(other.priority),
        tags: sorted([first.tags, other.tags].concat()),
        collections: sorted([first.collections, other.collections].concat()),
        created_at: first.created_at.min(other.created_at),
        updated_at: first.updated_at,
    }
}

/// Both were written by the user, so neither is thrown away. A note that already holds the
/// other as paragraphs of its own stays as it is, so that joining again adds nothing.
fn joined(one: String, two: String) -> String {
    let holds =
        |whole: &str, part: &str| format!("\n\n{whole}\n\n").contains(&format!("\n\n{part}\n\n"));
    if holds(&one, &two) {
        one
    } else if holds(&two, &one) {
        two
    } else {
        format!("{one}\n\n{two}")
    }
}

/// Whether the text is a date of the calendar, written as YYYY-MM-DD: SQLite gives a day
/// that does not exist as another one.
pub(crate) async fn is_date(
    connection: &mut SqliteConnection,
    text: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT date(?1) IS ?1")
        .bind(text)
        .fetch_one(connection)
        .await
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
        private: false,
        hidden_from_status_lists: false,
        priority: 0,
        tags: Vec::new(),
        collections: Vec::new(),
        created_at: now,
        updated_at: now,
    }
}

pub(crate) async fn entry(
    connection: &mut SqliteConnection,
    id: AnilistId,
) -> Result<Option<LibraryEntry>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT ",
        entry_columns!(),
        " FROM library_entries AS l WHERE l.anilist_id = ?"
    ))
    .bind(id.0)
    .fetch_optional(connection)
    .await
}

/// Takes a show off the list and out of the collections.
pub(crate) async fn delete_entry(
    connection: &mut SqliteConnection,
    id: AnilistId,
) -> Result<(), sqlx::Error> {
    for sql in [
        "DELETE FROM library_entries WHERE anilist_id = ?",
        "DELETE FROM collection_entries WHERE anilist_id = ?",
    ] {
        sqlx::query(sql)
            .bind(id.0)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

/// Writes an entry as changed here and now: always later than it was changed before, also within
/// the same second, or a tracker that was just in step with it would not hear of the change.
pub(crate) async fn put_entry(
    connection: &mut SqliteConnection,
    id: AnilistId,
    entry: &LibraryEntry,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT OR REPLACE INTO library_entries
           (anilist_id, status, progress, score, started_on, finished_on, rewatches, notes,
            private, hidden_from_status_lists, priority, tags, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                 max(?14, ifnull((SELECT updated_at + 1 FROM library_entries
                                  WHERE anilist_id = ?1), 0)))",
    )
    .bind(id.0)
    .bind(entry.status)
    .bind(entry.progress)
    .bind(entry.score)
    .bind(&entry.started_on)
    .bind(&entry.finished_on)
    .bind(entry.rewatches)
    .bind(&entry.notes)
    .bind(entry.private)
    .bind(entry.hidden_from_status_lists)
    .bind(entry.priority)
    .bind(json!(entry.tags).to_string())
    .bind(entry.created_at)
    .bind(now)
    .execute(&mut *connection)
    .await?;
    collections::put_show(connection, id, &entry.collections, now).await
}
