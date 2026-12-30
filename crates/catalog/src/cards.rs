// SPDX-License-Identifier: GPL-3.0-or-later

//! A show as the rows and grids of the pages show it: AniList's word on it, with what this
//! computer knows beside that.

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::{Airing, LibraryStatus, LocalAvailability};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Catalog, CatalogError, HomeShow};

pub(crate) const ALL_LISTS: [LibraryStatus; 5] = [
    LibraryStatus::Watching,
    LibraryStatus::Planning,
    LibraryStatus::Completed,
    LibraryStatus::Paused,
    LibraryStatus::Dropped,
];

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ShowCard {
    pub show: HomeShow,
    /// None when no file of the show was ever found.
    pub availability: Option<LocalAvailability>,
    /// The list the show is on.
    pub status: Option<LibraryStatus>,
    /// The episode to go on or to begin with. None while there is none.
    pub next: Option<NextEpisode>,
    /// The airing this card is about, or the one the show waits for.
    pub airing: Option<Airing>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct NextEpisode {
    pub episode: EpisodeNumber,
    /// A file of it on this computer. None while there is none.
    pub file_id: Option<i64>,
    /// 0 for an episode that was not started.
    pub position: f64,
    pub duration: Option<f64>,
    pub mode: Option<Mode>,
    /// Whether it came out after the last watched one was finished.
    pub new: bool,
}

/// Which show a card is of, and which of its airings.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct CardOf {
    pub id: AnilistId,
    pub airing: Option<Airing>,
}

impl From<AnilistId> for CardOf {
    fn from(id: AnilistId) -> Self {
        Self { id, airing: None }
    }
}

impl Catalog {
    /// The cards of shows AniList listed. One that has been removed since leaves a gap.
    pub(crate) async fn listed_cards(&self, of: &[CardOf]) -> Result<Vec<ShowCard>, CatalogError> {
        let mut cards = self.cards(of).await?;
        cards.retain(|card| card.show.info.is_some());
        Ok(cards)
    }

    /// The cards of these shows, in their order.
    pub(crate) async fn cards(&self, of: &[CardOf]) -> Result<Vec<ShowCard>, CatalogError> {
        let ids: Vec<AnilistId> = of.iter().map(|card| card.id).collect();
        let shows = self.home_shows(&ids).await?;
        let availability = self.database.local_availability_of(&ids).await?;
        let statuses = self.database.library_statuses(&ids).await?;
        let on_disk = self.database.episodes_on_disk(&ids).await?;
        let next = self.database.up_next(&ids, unix_now()).await?;
        let cards = of
            .iter()
            .zip(shows)
            .zip(next)
            .map(|((card, show), up_next)| {
                let next = up_next.next.map(|next| NextEpisode {
                    file_id: on_disk.get(&(card.id, next.episode.clone())).copied(),
                    episode: next.episode,
                    position: next.seconds,
                    duration: next.duration,
                    mode: up_next.mode,
                    new: up_next.new,
                });
                ShowCard {
                    availability: availability.get(&card.id).copied(),
                    status: statuses.get(&card.id).copied(),
                    next,
                    airing: card.airing,
                    show,
                }
            });
        Ok(cards.collect())
    }
}
