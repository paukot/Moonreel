// SPDX-License-Identifier: GPL-3.0-or-later

//! What a show is called where only its name and AniList's word on it are shown.

use moonreel_common::ids::AnilistId;
use moonreel_storage::KnownShow;
use serde::Serialize;
use ts_rs::TS;

use crate::shows::display_title;
use crate::{Catalog, CatalogError, ShowInfo};

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct HomeShow {
    pub anilist_id: AnilistId,
    /// Empty when nothing has named the show.
    pub title: String,
    /// What AniList says. None until it has been asked.
    pub info: Option<ShowInfo>,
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
}
