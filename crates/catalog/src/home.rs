// SPDX-License-Identifier: GPL-3.0-or-later

//! What Home lists. Continue watching and the planned shows come from this computer alone, so
//! that AniList being away takes nothing from them. The two lists that come from AniList are
//! two of its rows.

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_storage::{Airing, KnownShow};
use serde::Serialize;
use ts_rs::TS;

use crate::anilist::Priority;
use crate::rows::{CatalogRow, RowId};
use crate::shows::display_title;
use crate::{Catalog, CatalogError, ShowInfo};

/// The rows Home's two lists are.
const LISTS: [RowId; 2] = [RowId::Trending, RowId::Season];

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct CatalogHome {
    pub trending: HomeList,
    pub season: HomeList,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct HomeList {
    /// Empty until the list has been fetched.
    pub shows: Vec<ShowInfo>,
    pub fetched_at: Option<i64>,
    /// Whether asking AniList again is due.
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct HomeLocal {
    /// Those watched last first, and those that wait for an episode after all others.
    pub continue_watching: Vec<ContinueCard>,
    /// Planned shows of which nothing was watched.
    pub planned: Vec<HomeShow>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct HomeShow {
    pub anilist_id: AnilistId,
    /// Empty when nothing has named the show.
    pub title: String,
    /// What AniList says. None until it has been asked.
    pub info: Option<ShowInfo>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ContinueCard {
    pub show: HomeShow,
    /// The episode to go on with. None while the show waits for one.
    pub episode: Option<EpisodeNumber>,
    /// Whether the source has been seen to have that episode. A card of one it has not been
    /// seen to have opens the show's page, which asks.
    pub listed: bool,
    pub position: f64,
    pub duration: Option<f64>,
    pub mode: Option<Mode>,
    pub new: bool,
    /// The airing the show waits for, when it has no episode to go on with.
    pub awaited: Option<Airing>,
}

impl From<CatalogRow> for HomeList {
    fn from(row: CatalogRow) -> Self {
        Self {
            shows: row
                .shows
                .into_iter()
                .filter_map(|card| card.show.info)
                .collect(),
            fetched_at: row.fetched_at,
            stale: row.stale,
        }
    }
}

impl Catalog {
    /// Asks nobody.
    pub async fn local_home(&self) -> Result<HomeLocal, CatalogError> {
        let continued = self.continued().await?;
        let mut ids: Vec<AnilistId> = continued.iter().map(|show| show.anilist_id).collect();
        ids.extend(self.database.planned_shows().await?);
        let mut shows = self.home_shows(&ids).await?;
        let planned = shows.split_off(continued.len());
        let cards = continued.into_iter().zip(shows).map(|(card, show)| {
            let next = card.next;
            ContinueCard {
                show,
                position: next.as_ref().map_or(0.0, |next| next.seconds),
                duration: next.as_ref().and_then(|next| next.duration),
                listed: next.as_ref().is_some_and(|next| next.listed),
                episode: next.map(|next| next.episode),
                mode: card.mode,
                new: card.new,
                awaited: card.awaited,
            }
        });
        Ok(HomeLocal {
            continue_watching: cards.collect(),
            planned,
        })
    }

    /// These shows, in their order, each with what to call it: AniList's title in the chosen
    /// language, else the one stored for it, else the source's.
    pub(crate) async fn home_shows(
        &self,
        ids: &[AnilistId],
    ) -> Result<Vec<HomeShow>, CatalogError> {
        let language = self.settings.current().title_language;
        let known = self.database.known_shows(ids).await?;
        let shows = ids.iter().map(|id| {
            let KnownShow { stored, name } = known.get(id).cloned().unwrap_or_default();
            let title = stored
                .as_ref()
                .and_then(|stored| display_title(&stored.data, language))
                .map(Into::into);
            HomeShow {
                anilist_id: *id,
                title: title.or(name).unwrap_or_default(),
                info: stored.map(|stored| stored.data.into()),
            }
        });
        Ok(shows.collect())
    }

    /// Asks nobody.
    pub async fn home(&self) -> Result<CatalogHome, CatalogError> {
        let [trending, season] = LISTS;
        let row = async |id| {
            let rows = self.rows(&[id]).await?.into_iter();
            rows.map(HomeList::from)
                .next()
                .ok_or(CatalogError::NotFound)
        };
        Ok(CatalogHome {
            trending: row(trending).await?,
            season: row(season).await?,
        })
    }

    /// Asks AniList, in one request, for the lists that are old.
    pub async fn refresh_home(&self) -> Result<(), CatalogError> {
        self.refresh_rows(&LISTS, Priority::Visible).await
    }
}
