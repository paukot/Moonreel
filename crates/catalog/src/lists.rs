// SPDX-License-Identifier: GPL-3.0-or-later

//! The watchlist and the history, each row with what names its show. Both come from this
//! computer alone and ask nobody.

use std::collections::HashMap;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::{HistoryCursor, LibraryCounts, LibraryEntry, LibraryStatus};
use serde::Serialize;
use ts_rs::TS;

use crate::{Catalog, CatalogError, HomeShow};

/// A show's place on a list, as the pages show and change it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LibraryState {
    pub status: LibraryStatus,
    /// The number trackers show.
    pub progress: u32,
    /// 0 to 100.
    pub score: Option<u32>,
    /// ISO date.
    pub started_on: Option<String>,
    pub finished_on: Option<String>,
    pub rewatches: u32,
    pub notes: Option<String>,
}

impl From<LibraryEntry> for LibraryState {
    fn from(entry: LibraryEntry) -> Self {
        Self {
            status: entry.status,
            progress: entry.progress,
            score: entry.score,
            started_on: entry.started_on,
            finished_on: entry.finished_on,
            rewatches: entry.rewatches,
            notes: entry.notes,
        }
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct LibraryItem {
    pub show: HomeShow,
    pub entry: LibraryState,
    pub added_at: i64,
    pub last_watched_at: Option<i64>,
    /// The episode to go on with, when the source was seen to have it.
    pub next: Option<EpisodeNumber>,
    /// Whether it was started, and so is gone on with in the version it was started in.
    pub started: bool,
    /// The version the show was watched in.
    pub mode: Option<Mode>,
    /// Whether the next episode came out after the last watched one was finished.
    pub new: bool,
}

/// One list, the show added last first, and the size of every list.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct LibraryList {
    pub counts: LibraryCounts,
    pub entries: Vec<LibraryItem>,
}

/// One sitting in front of one episode.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct HistoryItem {
    pub id: i64,
    pub show: HomeShow,
    pub episode: EpisodeNumber,
    pub started_at: i64,
    /// Time the episode really ran, without pauses.
    pub seconds_watched: f64,
    /// The back end that played it, by the name the settings use.
    pub backend: String,
    pub mode: Option<Mode>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct HistoryPage {
    pub items: Vec<HistoryItem>,
    /// Where the next page begins. None after the last one.
    pub next: Option<HistoryCursor>,
}

impl Catalog {
    pub async fn library(&self, status: LibraryStatus) -> Result<LibraryList, CatalogError> {
        let rows = self.database.library_list(status).await?;
        let ids: Vec<AnilistId> = rows.entries.iter().map(|row| row.anilist_id).collect();
        let up = self.database.up_next(&ids, unix_now()).await?;
        let mut entries = Vec::new();
        for (row, up) in rows.entries.into_iter().zip(up) {
            let next = up.next.filter(|next| next.listed);
            entries.push(LibraryItem {
                show: self.home_show(row.anilist_id).await?,
                added_at: row.entry.created_at,
                last_watched_at: row.last_watched_at,
                started: next.as_ref().is_some_and(|next| next.seconds > 0.0),
                next: next.map(|next| next.episode),
                mode: up.mode,
                new: up.new,
                entry: row.entry.into(),
            });
        }
        Ok(LibraryList {
            counts: rows.counts,
            entries,
        })
    }

    /// Up to `limit` sittings from `before` on, the newest first.
    pub async fn history(
        &self,
        before: Option<HistoryCursor>,
        limit: u32,
    ) -> Result<HistoryPage, CatalogError> {
        // One more, to know whether anything follows.
        let mut rows = self
            .database
            .history_page(before, limit.saturating_add(1))
            .await?;
        let more = rows.len() > limit as usize;
        rows.truncate(limit as usize);
        let next = more.then(|| rows.last().map(|row| row.cursor())).flatten();
        // A page is often of few shows.
        let mut shows: HashMap<AnilistId, HomeShow> = HashMap::new();
        let mut items = Vec::new();
        for row in rows {
            let show = match shows.get(&row.anilist_id) {
                Some(show) => show.clone(),
                None => {
                    let show = self.home_show(row.anilist_id).await?;
                    shows.insert(row.anilist_id, show.clone());
                    show
                }
            };
            items.push(HistoryItem {
                id: row.id,
                show,
                episode: row.episode,
                started_at: row.started_at,
                seconds_watched: row.seconds_watched,
                backend: row.backend,
                mode: row.mode,
            });
        }
        Ok(HistoryPage { items, next })
    }
}
