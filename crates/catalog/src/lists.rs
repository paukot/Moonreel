// SPDX-License-Identifier: GPL-3.0-or-later

//! The watchlist, the history and the shows on disk, each with what names its show. All come from this
//! computer alone and ask nobody.

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::{HistoryCursor, LibraryCounts, LibraryEntry, LibraryStatus, LocalMakeup};
use serde::Serialize;
use ts_rs::TS;

use crate::cards::CardOf;
use crate::{Catalog, CatalogError, HomeShow, ShowCard};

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
    /// A file of that episode on this computer. None while there is none.
    pub file_id: Option<i64>,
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
    /// A file of the episode on this computer. None while there is none.
    pub file_id: Option<i64>,
    /// Where the episode stands now, after every sitting. 0 when nothing is kept.
    pub position: f64,
    pub duration: Option<f64>,
    pub watched: bool,
}

/// A show of which there are files on this computer.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct LocalShow {
    pub card: ShowCard,
    pub makeup: LocalMakeup,
    /// How many of its episodes were watched, by the marks or by the list.
    pub watched: u32,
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
        let going_on: Vec<AnilistId> = ids
            .iter()
            .zip(&up)
            .filter(|(_, up)| up.next.is_some())
            .map(|(id, _)| *id)
            .collect();
        let on_disk = self.database.episodes_on_disk(&going_on).await?;
        let shows = self.home_shows(&ids).await?;
        let entries = rows.entries.into_iter().zip(up).zip(shows);
        let entries = entries.map(|((row, up), show)| {
            let next = up.next.filter(|next| next.listed);
            LibraryItem {
                file_id: next.as_ref().and_then(|next| {
                    let episode = (show.anilist_id, next.episode.clone());
                    on_disk.get(&episode).copied()
                }),
                show,
                added_at: row.entry.created_at,
                last_watched_at: row.last_watched_at,
                started: next.as_ref().is_some_and(|next| next.seconds > 0.0),
                next: next.map(|next| next.episode),
                mode: up.mode,
                new: up.new,
                entry: row.entry.into(),
            }
        });
        Ok(LibraryList {
            counts: rows.counts,
            entries: entries.collect(),
        })
    }

    /// Every show with a file that is there, the one whose file was added last first.
    pub async fn local_shows(&self) -> Result<Vec<LocalShow>, CatalogError> {
        let ids = self.database.shows_on_disk().await?;
        let of: Vec<CardOf> = ids.iter().copied().map(CardOf::from).collect();
        let cards = self.cards(&of).await?;
        let mut makeup = self.database.local_makeup().await?;
        let watched = self.database.watched_counts(&ids).await?;
        let shows = ids.iter().zip(cards).map(|(id, card)| LocalShow {
            card,
            makeup: makeup.remove(id).unwrap_or_default(),
            watched: watched.get(id).copied().unwrap_or_default(),
        });
        Ok(shows.collect())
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
        let ids: Vec<AnilistId> = rows.iter().map(|row| row.anilist_id).collect();
        let shows = self.home_shows(&ids).await?;
        let on_disk = self.database.episodes_on_disk(&ids).await?;
        let items = rows.into_iter().zip(shows).map(|(row, show)| HistoryItem {
            id: row.id,
            file_id: on_disk.get(&(row.anilist_id, row.episode.clone())).copied(),
            position: row.position,
            duration: row.duration,
            watched: row.watched,
            show,
            episode: row.episode,
            started_at: row.started_at,
            seconds_watched: row.seconds_watched,
            backend: row.backend,
            mode: row.mode,
        });
        Ok(HistoryPage {
            items: items.collect(),
            next,
        })
    }
}
