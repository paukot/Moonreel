// SPDX-License-Identifier: GPL-3.0-or-later

//! The history file of ani-cli: what Moonreel takes from it and what it writes into it (G7).
//!
//! A line of it is `<episode>\tal:<AniList ID>\t<title>`: the last episode played of one show,
//! and the lines are in the order in which the shows were played (ani-cli's `update_history`).

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_common::redact::mark_show;
use serde::Serialize;
use sqlx::SqliteConnection;
use tokio::sync::Mutex;
use ts_rs::TS;

use crate::identity::brought_by_import;
use crate::import::{put_stub, read_up_to};
use crate::library::{self, LibraryEntry, LibraryStatus};
use crate::replace::write_replacing;
use crate::settings::SettingsStore;
use crate::{Database, StorageError};

/// Far more than a history holds. A file beyond it is neither read nor written over.
const LARGEST_FILE: u64 = 16 * 1024 * 1024;
/// More episodes than any show has: a line that names more is not believed.
const MOST_EPISODES: u32 = 10_000;
const LONGEST_TITLE: usize = 4096;

/// Where ani-cli keeps its history, found the way ani-cli finds it. A relative folder is no
/// folder: it would depend on where the program was started.
pub fn history_file(var: impl Fn(&str) -> Option<OsString>, home: &Path) -> PathBuf {
    let folder = |name: &str| {
        var(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let own = folder("ANI_CLI_HIST_DIR").unwrap_or_else(|| {
        folder("XDG_STATE_HOME")
            .unwrap_or_else(|| home.join(".local").join("state"))
            .join("ani-cli")
    });
    own.join("ani-hsts")
}

/// Why a line of the history is not imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SkipReason {
    /// The show is named by an ID that is not of AniList: an ani-cli of another source wrote it.
    LegacyId,
    Episode,
    Malformed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SkippedLine {
    /// The title in the line, or the whole line where it has none.
    pub title: String,
    pub reason: SkipReason,
}

/// What an import of the history does, or would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AnicliImport {
    pub file: String,
    pub found: bool,
    /// The shows the history names.
    pub shows: u32,
    pub added: u32,
    pub updated: u32,
    pub unchanged: u32,
    /// Episodes that are marked as watched by it.
    pub episodes: u32,
    pub skipped: Vec<SkippedLine>,
}

struct HistoryShow {
    id: AnilistId,
    /// The highest episode named for it.
    episode: u32,
    /// The episodes named that are not whole numbers, as they are written.
    between: Vec<String>,
    title: String,
}

#[derive(Default)]
struct Counts {
    added: u32,
    updated: u32,
    unchanged: u32,
    episodes: u32,
}

pub struct AnicliHistory {
    file: PathBuf,
    database: Database,
    settings: Arc<SettingsStore>,
    /// Two marks at once would each rewrite the file without the other's line.
    writing: Mutex<()>,
}

impl AnicliHistory {
    pub fn new(file: PathBuf, database: Database, settings: Arc<SettingsStore>) -> Self {
        Self {
            file,
            database,
            settings,
            writing: Mutex::new(()),
        }
    }

    /// Takes the history into the library, or with `commit` unset only says what that would do.
    pub async fn import(&self, commit: bool, now: i64) -> Result<AnicliImport, StorageError> {
        let file = self.file.clone();
        let read = tokio::task::spawn_blocking(move || read(&file))
            .await
            .unwrap_or_else(|error| Err(io::Error::other(error)))
            .map_err(|source| StorageError::HistoryUnreadable {
                path: self.file.clone(),
                source,
            })?;

        let found = read.is_some();
        let (content, changed_at) = read.unwrap_or_default();
        let (shows, skipped) = parsed(&content);
        let seen_at = changed_at.min(now);
        let counts = self
            .database
            .import_anicli(&shows, seen_at, now, commit)
            .await?;
        Ok(AnicliImport {
            file: self.file.display().to_string(),
            found,
            shows: u32::try_from(shows.len()).unwrap_or(u32::MAX),
            added: counts.added,
            updated: counts.updated,
            unchanged: counts.unchanged,
            episodes: counts.episodes,
            skipped,
        })
    }

    /// Writes into the history that the episodes have been played, as ani-cli would have, if
    /// the setting `library.anicli_writeback` asks for it. What was played last is what the
    /// history says, also when it is an earlier episode. A mark is never failed by this.
    pub async fn watched(&self, id: AnilistId, episodes: &[EpisodeNumber]) {
        self.write_back(id, episodes, Cause::Playback).await;
    }

    /// As [`Self::watched`] for marks set by hand. They play nothing, so they never take the
    /// show's line back to an earlier episode.
    pub async fn marked_by_hand(&self, id: AnilistId, episodes: &[EpisodeNumber]) {
        self.write_back(id, episodes, Cause::Hand).await;
    }

    async fn write_back(&self, id: AnilistId, episodes: &[EpisodeNumber], cause: Cause) {
        if !self.settings.current().library_anicli_writeback {
            return;
        }
        if let Err(error) = self.write(id, episodes, cause).await {
            tracing::warn!(%error, "the history of ani-cli could not be written");
        }
    }

    async fn write(
        &self,
        id: AnilistId,
        episodes: &[EpisodeNumber],
        cause: Cause,
    ) -> Result<(), StorageError> {
        let Some(episode) = episodes
            .iter()
            .max_by(|one, two| one.sort_value().total_cmp(&two.sort_value()))
        else {
            return Ok(());
        };
        // ani-cli finds the show again by searching for this title.
        let source = self.database.latest_source(id).await?;
        let mut title = source.map(|source| source.title().to_owned());
        if title.as_ref().is_none_or(String::is_empty) {
            title = self.database.show_title(id).await?;
        }
        let Some(title) = title.filter(|title| !title.is_empty()) else {
            tracing::warn!(
                anilist_id = %mark_show(id),
                "no title to write into ani-cli's history"
            );
            return Ok(());
        };
        let line = format!("{}\tal:{}\t{}\n", field(&episode.0), id.0, field(&title));
        let not_below = match cause {
            Cause::Playback => None,
            Cause::Hand => Some(episode.sort_value()),
        };

        let _writing = self.writing.lock().await;
        let file = self.file.clone();
        tokio::task::spawn_blocking(move || rewrite(&file, id, &line, not_below))
            .await
            .unwrap_or_else(|error| Err(io::Error::other(error)))?;
        Ok(())
    }
}

/// Why the history is written.
enum Cause {
    Playback,
    Hand,
}

/// A tab or an end of line would break the line into other fields.
fn field(text: &str) -> String {
    text.replace(char::is_control, " ")
}

/// The content and the time of its last change, or nothing where there is no file.
fn read(file: &Path) -> io::Result<Option<(Vec<u8>, i64)>> {
    let content = match read_up_to(file, LARGEST_FILE) {
        Ok(Some(content)) => content,
        Ok(None) => return Err(io::Error::from(io::ErrorKind::FileTooLarge)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let changed_at = std::fs::metadata(file)?
        .modified()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .unwrap_or_default();
    Ok(Some((content, changed_at)))
}

/// The history with `line` as its newest one, in the place of the show's older line. Every
/// other line stays as it was, byte for byte. Nothing is written where the show's line names
/// an episode that is not below `not_below`.
fn rewrite(file: &Path, id: AnilistId, line: &str, not_below: Option<f64>) -> io::Result<()> {
    let old = read(file)?.map(|(content, _)| content);
    let key = format!("al:{}", id.0);
    // An older ani-cli wrote more behind the ID, after a colon.
    let is_ours = |line: &[u8]| {
        line.split(|byte| *byte == b'\t')
            .nth(1)
            .map(<[u8]>::trim_ascii_end)
            .and_then(|field| field.strip_prefix(key.as_bytes()))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(b":"))
    };
    let episode_of = |line: &[u8]| {
        let field = line.split(|byte| *byte == b'\t').next()?;
        std::str::from_utf8(field).ok()?.parse::<f64>().ok()
    };
    if let Some(marked) = not_below {
        let mut ours = old
            .iter()
            .flat_map(|old| old.split(|byte| *byte == b'\n'))
            .filter(|line| is_ours(line));
        if ours.any(|line| episode_of(line).is_some_and(|there| there >= marked)) {
            return Ok(());
        }
    }
    let mut new: Vec<u8> = old
        .iter()
        .flat_map(|old| old.split_inclusive(|byte| *byte == b'\n'))
        .filter(|line| !is_ours(line))
        .flatten()
        .copied()
        .collect();
    if new.last().is_some_and(|byte| *byte != b'\n') {
        new.push(b'\n');
    }
    new.extend_from_slice(line.as_bytes());
    if old.as_ref() == Some(&new) {
        return Ok(());
    }
    write_replacing(file, &new)
}

/// The shows of a history, each once and in the order of their last line, and the lines that
/// cannot be taken.
fn parsed(content: &[u8]) -> (Vec<HistoryShow>, Vec<SkippedLine>) {
    let mut shows: Vec<HistoryShow> = Vec::new();
    let mut skipped = Vec::new();
    for line in content.split(|byte| *byte == b'\n') {
        let line = String::from_utf8_lossy(line.strip_suffix(b"\r").unwrap_or(line));
        if line.trim().is_empty() {
            continue;
        }
        let mut fields = line.splitn(3, '\t');
        let (Some(episode), Some(id), Some(title)) = (fields.next(), fields.next(), fields.next())
        else {
            skipped.push(skip(&line, SkipReason::Malformed));
            continue;
        };
        let title = shortened(&field(title));
        let Some(id) = anilist_id(id) else {
            skipped.push(skip(&title, SkipReason::LegacyId));
            continue;
        };
        let Some((whole, between)) = numbered(episode) else {
            skipped.push(skip(&title, SkipReason::Episode));
            continue;
        };
        let older = shows.iter().position(|show| show.id == id);
        let mut show = match older {
            Some(index) => shows.remove(index),
            None => HistoryShow {
                id,
                episode: 0,
                between: Vec::new(),
                title: String::new(),
            },
        };
        show.episode = show.episode.max(whole);
        show.between.extend(between);
        show.title = title;
        shows.push(show);
    }
    (shows, skipped)
}

fn skip(text: &str, reason: SkipReason) -> SkippedLine {
    SkippedLine {
        title: shortened(&field(text)),
        reason,
    }
}

fn shortened(text: &str) -> String {
    let end = text.floor_char_boundary(LONGEST_TITLE);
    text[..end].to_owned()
}

/// `al:<ID>`, which is also read with more behind a colon, as ani-cli reads it.
fn anilist_id(text: &str) -> Option<AnilistId> {
    let number = text.strip_prefix("al:")?;
    let number = number.split(':').next()?;
    number.parse().ok().filter(|id| *id > 0).map(AnilistId)
}

/// The whole episodes up to the one named, and the one named if it lies between two.
fn numbered(text: &str) -> Option<(u32, Option<String>)> {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let (whole, part) = match text.split_once('.') {
        Some((whole, part)) => (whole, Some(part)),
        None => (text, None),
    };
    if !digits(whole) || part.is_some_and(|part| !digits(part) || part.len() > 8) {
        return None;
    }
    let whole = whole.parse().ok().filter(|whole| *whole <= MOST_EPISODES)?;
    Some((whole, part.map(|_| text.to_owned())))
}

impl Database {
    /// The shows of the history as watched episodes and list entries, in one transaction, which
    /// is given up unless `commit` is set. An import only adds: a mark that is there keeps its
    /// time and a position is left alone.
    async fn import_anicli(
        &self,
        shows: &[HistoryShow],
        seen_at: i64,
        now: i64,
        commit: bool,
    ) -> Result<Counts, StorageError> {
        let mut transaction = self.writer()?.begin().await?;
        let mut counts = Counts::default();
        for (index, show) in shows.iter().enumerate() {
            // The history has no times, only an order: the last line is the latest one.
            let behind = i64::try_from(shows.len() - 1 - index).unwrap_or_default();
            let at = seen_at.saturating_sub(behind).max(0);
            put_stub(&mut transaction, show.id, None, Some(&show.title)).await?;

            let mut marked = 0;
            let whole = (1..=show.episode).map(|episode| episode.to_string());
            for episode in whole.chain(show.between.iter().cloned()) {
                marked += mark(&mut transaction, show.id, EpisodeNumber(episode), at).await?;
            }
            counts.episodes = counts.episodes.saturating_add(marked);
            let mut brought = marked > 0;

            match library::entry(&mut transaction, show.id).await? {
                None => {
                    let entry = LibraryEntry {
                        status: LibraryStatus::Watching,
                        progress: library::counted_on(&mut transaction, show.id, 0).await?,
                        score: None,
                        started_on: None,
                        finished_on: None,
                        rewatches: 0,
                        notes: None,
                        created_at: at,
                        updated_at: at,
                    };
                    library::put_entry(&mut transaction, show.id, &entry, at).await?;
                    counts.added += 1;
                    brought = true;
                }
                Some(old) => {
                    let progress =
                        library::counted_on(&mut transaction, show.id, old.progress).await?;
                    let more = progress > old.progress;
                    if more {
                        let status = if old.status == LibraryStatus::Planning {
                            LibraryStatus::Watching
                        } else {
                            old.status
                        };
                        let entry = LibraryEntry {
                            status,
                            progress,
                            ..old
                        };
                        library::put_entry(&mut transaction, show.id, &entry, now).await?;
                    }
                    brought |= more;
                    if more || marked > 0 {
                        counts.updated += 1;
                    } else {
                        counts.unchanged += 1;
                    }
                }
            }
            if brought {
                brought_by_import(&mut transaction, show.id).await?;
            }
        }
        if commit {
            transaction.commit().await?;
        }
        Ok(counts)
    }
}

/// 1 where the episode was not marked as watched, else 0.
async fn mark(
    connection: &mut SqliteConnection,
    id: AnilistId,
    episode: EpisodeNumber,
    at: i64,
) -> Result<u32, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO watch_progress
           (anilist_id, episode, episode_sort, watched, watched_at, updated_at)
         VALUES (?1, ?2, ?3, 1, ?4, ?4)
         ON CONFLICT (anilist_id, episode) DO UPDATE SET
           watched = 1,
           watched_at = excluded.watched_at,
           updated_at = max(updated_at, excluded.updated_at)
         WHERE watched = 0",
    )
    .bind(id.0)
    .bind(&episode.0)
    .bind(episode.sort_value())
    .bind(at)
    .execute(connection)
    .await?;
    Ok(u32::from(result.rows_affected() > 0))
}
