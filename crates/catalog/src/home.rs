// SPDX-License-Identifier: GPL-3.0-or-later

//! The trending and the season list, as Browse and Schedule show them: two of the rows.

use moonreel_common::ids::AnilistId;
use moonreel_storage::KnownShow;
use serde::Serialize;
use ts_rs::TS;

use crate::anilist::Priority;
use crate::rows::{CatalogRow, RowId};
use crate::shows::display_title;
use crate::{Catalog, CatalogError, ShowInfo};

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
pub struct HomeShow {
    pub anilist_id: AnilistId,
    /// Empty when nothing has named the show.
    pub title: String,
    /// What AniList says. None until it has been asked.
    pub info: Option<ShowInfo>,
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
