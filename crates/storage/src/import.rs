// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a library export back (docs/07-data-and-storage.md, Moonreel's own export). The
//! file is anyone's text until it is checked, and an import only adds: what this computer has
//! stays, and the file fills what is missing.

use std::collections::{BTreeMap, HashSet};
use std::io::{self, Read};
use std::path::Path;

use moonreel_common::ids::AnilistId;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::SqliteConnection;
use ts_rs::TS;

use crate::collections;
use crate::export::{FORMAT, FileEntry, LARGEST_FILE, LibraryFile, VERSION};
use crate::identity::brought_by_import;
use crate::library::{
    self, HIGHEST_PRIORITY, LONGEST_NAME, LONGEST_NOTES, LibraryEntry, LibraryStatus,
    MOST_EPISODES, MOST_REWATCHES, sorted,
};
use crate::progress::merge_progress;
use crate::settings::Backend;
use crate::sources::mode_name;
use crate::{Database, StorageError};

const LONGEST_TITLE: usize = 4 * 1024;
const LONGEST_EPISODE: usize = 64;
const LONGEST_BACKEND: usize = 64;
/// Some 115 days.
const MOST_SECONDS: f64 = 1e7;
/// The year 2100 in Unix seconds.
const LATEST_TIME: i64 = 4_102_444_800;
/// Of a sitting whose file does not say who played it.
const UNKNOWN_BACKEND: &str = "unknown";

/// What an import changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ImportSummary {
    /// Shows newly on a list.
    pub added: u32,
    /// Shows that were on a list and got more.
    pub updated: u32,
    /// Episodes whose mark or position is new here.
    pub episodes: u32,
    /// Sittings added to the history.
    pub history: u32,
    /// Shows newly removed from Continue watching.
    pub hidden: u32,
}

impl LibraryFile {
    /// Reads and checks a file, without writing anything.
    pub fn read(file: &Path) -> Result<Self, StorageError> {
        let content = read_up_to(file, LARGEST_FILE).map_err(StorageError::ImportUnreadable)?;
        match content {
            Some(content) => Self::parse(&content),
            None => Err(invalid("the file is too large")),
        }
    }

    /// Checks the format and the version first, so that a file from a newer Moonreel is named
    /// as such whatever else it holds, and then every value but the calendar dates, which the
    /// import checks before it writes.
    pub fn parse(content: &[u8]) -> Result<Self, StorageError> {
        // A mark that some editors put at the front of a file.
        let content = content.strip_prefix(b"\xef\xbb\xbf").unwrap_or(content);
        let value: Value = serde_json::from_slice(content).map_err(|_| invalid("not JSON"))?;
        if value.get("format") != Some(&json!(FORMAT)) {
            return Err(invalid("not a library export"));
        }
        match value.get("version").and_then(Value::as_u64) {
            Some(version) if version > u64::from(VERSION) => {
                return Err(StorageError::ImportNewer { found: version });
            }
            Some(1..) => {}
            _ => return Err(invalid("no version that is known")),
        }
        let file: Self =
            serde_json::from_value(value).map_err(|error| StorageError::ImportInvalid {
                reason: error.to_string(),
            })?;
        file.check()?;
        Ok(file)
    }

    fn check(&self) -> Result<(), StorageError> {
        for entry in &self.entries {
            show(entry.anilist_id)?;
            names(entry.mal_id, entry.title.as_deref())?;
            check(entry.progress <= MOST_EPISODES, "a progress count")?;
            check(entry.score.is_none_or(|score| score <= 100), "a score")?;
            check(entry.rewatches <= MOST_REWATCHES, "a rewatch count")?;
            let notes = entry.notes.as_deref().unwrap_or_default();
            check(notes.len() <= LONGEST_NOTES, "the length of notes")?;
            check(entry.priority <= HIGHEST_PRIORITY, "a priority")?;
            list_names(&entry.tags)?;
            list_names(&entry.collections)?;
            entry.added_at.map_or(Ok(()), time)?;
            entry.updated_at.map_or(Ok(()), time)?;
        }
        list_names(&self.collections)?;
        for named in &self.shows {
            show(named.anilist_id)?;
            names(named.mal_id, named.title.as_deref())?;
        }
        for row in &self.progress {
            show(row.anilist_id)?;
            episode(&row.episode)?;
            seconds(row.position_s)?;
            row.duration_s.map_or(Ok(()), seconds)?;
            row.watched_at.map_or(Ok(()), time)?;
            time(row.updated_at)?;
        }
        for sitting in &self.history {
            show(sitting.anilist_id)?;
            episode(&sitting.episode)?;
            seconds(sitting.seconds_watched)?;
            time(sitting.started_at)?;
            sitting.ended_at.map_or(Ok(()), time)?;
            let backend = sitting.backend.as_deref().unwrap_or_default();
            check(backend.len() <= LONGEST_BACKEND, "the name of a player")?;
        }
        for hidden in &self.hidden {
            show(hidden.anilist_id)?;
            time(hidden.hidden_at)?;
        }
        Ok(())
    }
}

/// The content of a plain file, or None when it is longer than `most`. A pipe or a device
/// is not opened: it need not ever end.
pub(crate) fn read_up_to(file: &Path, most: u64) -> io::Result<Option<Vec<u8>>> {
    if !std::fs::metadata(file)?.is_file() {
        return Err(io::Error::other("not a file"));
    }
    let mut content = Vec::new();
    std::fs::File::open(file)?
        .take(most.saturating_add(1))
        .read_to_end(&mut content)?;
    Ok((content.len() as u64 <= most).then_some(content))
}

fn invalid(reason: &str) -> StorageError {
    StorageError::ImportInvalid {
        reason: reason.into(),
    }
}

fn check(holds: bool, what: &str) -> Result<(), StorageError> {
    if holds {
        Ok(())
    } else {
        Err(StorageError::ImportInvalid {
            reason: format!("{what} is not possible"),
        })
    }
}

fn show(id: u32) -> Result<(), StorageError> {
    check(id > 0, "a show ID")
}

fn names(mal_id: Option<u32>, title: Option<&str>) -> Result<(), StorageError> {
    check(mal_id != Some(0), "a MyAnimeList ID")?;
    check(
        title.is_none_or(|title| title.len() <= LONGEST_TITLE),
        "the length of a title",
    )
}

fn list_names(names: &[String]) -> Result<(), StorageError> {
    let fits = |name: &String| name.len() <= LONGEST_NAME;
    check(names.iter().all(fits), "the length of a name")
}

fn episode(number: &str) -> Result<(), StorageError> {
    check(
        !number.is_empty()
            && number.len() <= LONGEST_EPISODE
            && !number.chars().any(char::is_control),
        "an episode number",
    )
}

fn seconds(seconds: f64) -> Result<(), StorageError> {
    check((0.0..=MOST_SECONDS).contains(&seconds), "a length of time")
}

fn time(time: i64) -> Result<(), StorageError> {
    check((0..=LATEST_TIME).contains(&time), "a time")
}

impl Database {
    /// Merges a checked file into the library, all of it or nothing. Merging it a second time
    /// changes nothing.
    pub async fn import_library(
        &self,
        file: &LibraryFile,
        now: i64,
    ) -> Result<ImportSummary, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        for entry in &file.entries {
            for date in [&entry.started_on, &entry.finished_on]
                .into_iter()
                .flatten()
            {
                if !library::is_date(&mut transaction, date).await? {
                    return Err(invalid("a date is not possible"));
                }
            }
        }

        let mut summary = ImportSummary::default();
        for entry in &file.entries {
            put_stub(
                &mut transaction,
                AnilistId(entry.anilist_id),
                entry.mal_id,
                entry.title.as_deref(),
            )
            .await?;
        }
        for named in &file.shows {
            let id = AnilistId(named.anilist_id);
            put_stub(&mut transaction, id, named.mal_id, named.title.as_deref()).await?;
        }
        // The shows that got a watched mark, whose count may have risen, and all that got
        // anything.
        let mut marked = HashSet::new();
        let mut brought = HashSet::new();
        for row in &file.progress {
            let (changed, newly_watched) = merge_progress(&mut transaction, row, now).await?;
            summary.episodes += u32::from(changed);
            if changed {
                brought.insert(row.anilist_id);
            }
            if newly_watched {
                marked.insert(row.anilist_id);
            }
        }
        add_history(&mut transaction, file, &mut summary, &mut brought).await?;
        for hidden in &file.hidden {
            // A removal dated ahead would keep the show hidden after it is watched again.
            let result = sqlx::query(
                "INSERT INTO continue_hidden (anilist_id, hidden_at) VALUES (?1, min(?2, ?3))
                 ON CONFLICT (anilist_id) DO UPDATE SET hidden_at = excluded.hidden_at
                 WHERE ?2 <= ?3 AND excluded.hidden_at > continue_hidden.hidden_at",
            )
            .bind(hidden.anilist_id)
            .bind(hidden.hidden_at)
            .bind(now)
            .execute(&mut *transaction)
            .await?;
            summary.hidden += u32::from(result.rows_affected() > 0);
        }
        let entries = &file.entries;
        merge_entries(
            &mut transaction,
            entries,
            &marked,
            now,
            &mut summary,
            &mut brought,
        )
        .await?;
        for name in sorted(file.collections.clone()) {
            collections::put(&mut transaction, &name, now).await?;
        }
        for id in brought {
            brought_by_import(&mut transaction, AnilistId(id)).await?;
        }
        transaction.commit().await?;
        Ok(summary)
    }
}

/// Names a show that AniList has not described here. What is stored about it already stays.
pub(crate) async fn put_stub(
    connection: &mut SqliteConnection,
    id: AnilistId,
    mal_id: Option<u32>,
    title: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO shows (anilist_id, mal_id, title_romaji) VALUES (?, ?, ?)
         ON CONFLICT (anilist_id) DO UPDATE SET
           mal_id = coalesce(shows.mal_id, excluded.mal_id),
           title_romaji = coalesce(shows.title_romaji, excluded.title_romaji)
         WHERE shows.fetched_at = 0",
    )
    .bind(id.0)
    .bind(mal_id)
    .bind(title.filter(|title| !title.is_empty()))
    .execute(connection)
    .await?;
    Ok(())
}

/// A sitting is the same one when the show, the episode and the start are. One that is here
/// already stays as it is.
async fn add_history(
    connection: &mut SqliteConnection,
    file: &LibraryFile,
    summary: &mut ImportSummary,
    brought: &mut HashSet<u32>,
) -> Result<(), sqlx::Error> {
    let known: Vec<(u32, String, i64)> =
        sqlx::query_as("SELECT anilist_id, episode, started_at FROM history_events")
            .fetch_all(&mut *connection)
            .await?;
    let mut known: HashSet<(u32, String, i64)> = known.into_iter().collect();
    for sitting in &file.history {
        let key = (
            sitting.anilist_id,
            sitting.episode.clone(),
            sitting.started_at,
        );
        if !known.insert(key) {
            continue;
        }
        let backend = sitting
            .backend
            .as_deref()
            .filter(|name| serde_json::from_value::<Backend>(json!(name)).is_ok())
            .unwrap_or(UNKNOWN_BACKEND);
        sqlx::query(
            "INSERT INTO history_events
               (anilist_id, episode, started_at, ended_at, seconds_watched, backend, was_local,
                mode)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(sitting.anilist_id)
        .bind(&sitting.episode)
        .bind(sitting.started_at)
        .bind(sitting.ended_at)
        .bind(sitting.seconds_watched)
        .bind(backend)
        .bind(sitting.was_local)
        .bind(sitting.mode.map(|mode| mode_name(Some(mode))))
        .execute(&mut *connection)
        .await?;
        summary.history += 1;
        brought.insert(sitting.anilist_id);
    }
    Ok(())
}

/// The entries of the file, and the count of every listed show that got a watched mark.
async fn merge_entries(
    connection: &mut SqliteConnection,
    entries: &[FileEntry],
    marked: &HashSet<u32>,
    now: i64,
    summary: &mut ImportSummary,
    brought: &mut HashSet<u32>,
) -> Result<(), sqlx::Error> {
    // As it was, and as it will be.
    let mut merged: BTreeMap<u32, (Option<LibraryEntry>, Option<LibraryEntry>)> = BTreeMap::new();
    let ids = entries.iter().map(|entry| entry.anilist_id);
    for id in ids.chain(marked.iter().copied()) {
        let old = library::entry(connection, AnilistId(id)).await?;
        merged.insert(id, (old.clone(), old));
    }
    for entry in entries {
        let Some((_, new)) = merged.get_mut(&entry.anilist_id) else {
            continue;
        };
        let theirs = theirs(entry, now);
        *new = Some(match new.take() {
            Some(ours) => combined(ours, theirs),
            None => theirs,
        });
    }
    for (id, (old, new)) in merged {
        let Some(mut new) = new else { continue };
        let id = AnilistId(id);
        // A new entry keeps the count of the file: someone who watches a show again has marks
        // beyond their count.
        if marked.contains(&id.0) && old.is_some() {
            let before = new.progress;
            new.progress = library::counted_on(connection, id, before).await?;
            // A show of which an episode is watched is not one still to be begun.
            if new.progress > before && new.status == LibraryStatus::Planning {
                new.status = LibraryStatus::Watching;
            }
        }
        let changed_at = match &old {
            None => {
                summary.added += 1;
                new.updated_at
            }
            Some(old) if *old == new => continue,
            Some(old) => {
                // The day it was added is not something that changed here.
                let same = LibraryEntry {
                    created_at: old.created_at,
                    ..new.clone()
                };
                if same == *old {
                    sqlx::query("UPDATE library_entries SET created_at = ? WHERE anilist_id = ?")
                        .bind(new.created_at)
                        .bind(id.0)
                        .execute(&mut *connection)
                        .await?;
                    brought.insert(id.0);
                    continue;
                }
                summary.updated += 1;
                now
            }
        };
        library::put_entry(connection, id, &new, changed_at).await?;
        brought.insert(id.0);
    }
    Ok(())
}

/// The entry as the file has it. A day that has not come yet is today.
fn theirs(entry: &FileEntry, now: i64) -> LibraryEntry {
    let notes = entry
        .notes
        .as_ref()
        .map(|notes| notes.replace("\r\n", "\n"));
    LibraryEntry {
        status: entry.status,
        progress: entry.progress,
        score: entry.score,
        started_on: entry.started_on.clone(),
        finished_on: entry.finished_on.clone(),
        rewatches: entry.rewatches,
        notes: notes.filter(|notes| !notes.trim().is_empty()),
        private: entry.private,
        hidden_from_status_lists: entry.hidden_from_status_lists,
        priority: entry.priority,
        tags: sorted(entry.tags.clone()),
        collections: sorted(entry.collections.clone()),
        created_at: entry.added_at.unwrap_or(now).min(now),
        updated_at: entry.updated_at.unwrap_or(now).min(now),
    }
}

/// Whether the entry is still as the history import of version 0.1 made it: watching, never
/// changed, and with nothing that somebody has said about it.
fn untouched(entry: &LibraryEntry) -> bool {
    entry.status == LibraryStatus::Watching
        && entry.created_at == entry.updated_at
        && entry.score.is_none()
        && entry.started_on.is_none()
        && entry.finished_on.is_none()
        && entry.rewatches == 0
        && entry.notes.is_none()
}

/// What this computer has stays, the file fills what is missing, and the higher counts and
/// both notes are kept. The list follows the side that got further, but a `completed` or
/// `dropped` here is not undone by a `watching` there. At an equal count the file's
/// `completed` or `dropped` is taken over an entry that is still as that history import made
/// it: such a history says nothing of either.
fn combined(ours: LibraryEntry, theirs: LibraryEntry) -> LibraryEntry {
    let settles = |status| matches!(status, LibraryStatus::Completed | LibraryStatus::Dropped);
    let further = theirs.progress > ours.progress
        && !(settles(ours.status) && theirs.status == LibraryStatus::Watching);
    let finishes = theirs.progress == ours.progress && settles(theirs.status) && untouched(&ours);
    let status = if further || finishes {
        theirs.status
    } else {
        ours.status
    };
    LibraryEntry {
        status,
        ..library::merged(ours, theirs)
    }
}
