// SPDX-License-Identifier: GPL-3.0-or-later

//! The show cache and its lifetimes (docs/07-data-and-storage.md, Caches and their limits).

use std::time::Duration;

use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::settings::TitleLanguage;
use moonreel_storage::{ShowData, StoredShow, StoredSource};
use serde::Serialize;
use ts_rs::TS;

use crate::anilist::{AnilistClient, PAGE, Priority};
use crate::{Catalog, CatalogError};

const HOUR: Duration = Duration::from_secs(3600);
/// The show page of a show that still airs.
const AIRING_LIFETIME: Duration = HOUR.saturating_mul(6);
const LIFETIME: Duration = HOUR.saturating_mul(7 * 24);
/// What a list shows of a show.
pub(crate) const LIST_LIFETIME: Duration = HOUR.saturating_mul(24);
/// A row that nothing of the user's refers to goes after this long without a new fetch.
const KEPT_UNUSED: Duration = HOUR.saturating_mul(90 * 24);

/// A show as the page gets it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ShowInfo {
    #[serde(flatten)]
    #[ts(flatten)]
    pub data: ShowData,
    /// Whether the image protocol has a poster for this show.
    pub poster: bool,
    pub banner: bool,
}

impl From<ShowData> for ShowInfo {
    fn from(data: ShowData) -> Self {
        Self {
            poster: data.cover_url_extra_large.is_some() || data.cover_url.is_some(),
            banner: data.banner_url.is_some(),
            data,
        }
    }
}

/// What the database holds of a show.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedShow {
    /// None while AniList has not filled the row.
    pub info: Option<ShowInfo>,
    pub fetched_at: Option<i64>,
    /// Whether asking AniList again is due.
    pub stale: bool,
}

/// The title in the chosen language, else in the next one there is.
pub fn display_title(show: &ShowData, language: TitleLanguage) -> Option<&str> {
    let chosen = match language {
        TitleLanguage::English => &show.title_english,
        TitleLanguage::Romaji => &show.title_romaji,
        TitleLanguage::Native => &show.title_native,
    };
    [
        chosen,
        &show.title_romaji,
        &show.title_english,
        &show.title_native,
    ]
    .into_iter()
    .find_map(|title| title.as_deref().filter(|title| !title.is_empty()))
}

/// Whether the fields of the show page have to be asked for again.
fn is_stale(stored: Option<&StoredShow>, now: i64) -> bool {
    let Some(stored) = stored.filter(|stored| stored.detail) else {
        return true;
    };
    let lifetime = match stored.data.status.as_deref() {
        Some("RELEASING") => AIRING_LIFETIME,
        _ => LIFETIME,
    };
    older_than(stored.fetched_at, lifetime, now)
}

/// A time in the future counts as old: the clock was changed.
pub(crate) fn older_than(at: i64, lifetime: Duration, now: i64) -> bool {
    u64::try_from(now - at).map_or(true, |age| age >= lifetime.as_secs())
}

impl Catalog {
    /// Asks nobody.
    pub async fn show(&self, id: AnilistId) -> Result<CachedShow, CatalogError> {
        let stored = self.database.show(id).await?;
        let stale = is_stale(stored.as_ref(), unix_now());
        Ok(CachedShow {
            fetched_at: stored.as_ref().map(|stored| stored.fetched_at),
            info: stored.map(|stored| stored.data.into()),
            stale,
        })
    }

    /// What to call a show: AniList's title in the chosen language, else the one stored for
    /// it, else the source's. Empty where nothing has named it.
    pub async fn title(
        &self,
        id: AnilistId,
        info: Option<&ShowInfo>,
        source: Option<&StoredSource>,
    ) -> Result<String, CatalogError> {
        let language = self.settings.current().title_language;
        if let Some(title) = info.and_then(|info| display_title(&info.data, language)) {
            return Ok(title.into());
        }
        Ok(match self.database.show_title(id).await? {
            Some(title) => title,
            None => source
                .and_then(|source| source.source_title.clone())
                .unwrap_or_default(),
        })
    }

    /// The same for a show of which nothing is at hand. AniList is not asked.
    pub async fn stored_title(&self, id: AnilistId) -> Result<String, CatalogError> {
        Ok(self.home_show(id).await?.title)
    }

    /// Asks AniList about a show, if what is cached is old or partial.
    pub async fn refresh_show(&self, id: AnilistId) -> Result<(), CatalogError> {
        self.refresh_show_from(&self.anilist, id).await
    }

    pub(crate) async fn refresh_show_from(
        &self,
        anilist: &AnilistClient,
        id: AnilistId,
    ) -> Result<(), CatalogError> {
        let stored = self.database.show(id).await?;
        if !is_stale(stored.as_ref(), unix_now()) {
            return Ok(());
        }
        match anilist.detail(id, Priority::Visible).await? {
            Some(show) => self.database.put_show(&show, unix_now()).await?,
            None => {
                self.forget_adult(id).await?;
            }
        }
        Ok(())
    }

    /// Says that the library may name shows that are not described yet.
    pub fn shows_added(&self) {
        self.added.notify_one();
    }

    /// Asks about the shows that are not described: at once, after shows have been added, and
    /// when AniList answers again after a request that failed. It does not end, and it is for one task, so that the same
    /// is never asked twice at once. `told` is called when the lists show something else.
    pub async fn keep_described(&self, told: impl Fn()) {
        loop {
            if self.fetch_missing().await {
                told();
            }
            tokio::select! {
                () = self.added.notified() => {}
                () = self.anilist.recovered() => {}
            }
        }
    }

    /// Asks AniList, in the background, for the shows the library names that it has not
    /// described: an import brings them in with a title at most. Whether the lists show
    /// something else by this. What cannot be asked now stays to be asked.
    pub async fn fetch_missing(&self) -> bool {
        let mut changed = false;
        if let Err(error) = self.ask_for_missing(&mut changed).await {
            tracing::info!(%error, "shows of the library are not described yet");
        }
        changed
    }

    async fn ask_for_missing(&self, changed: &mut bool) -> Result<(), CatalogError> {
        let mut unknown = self.database.shows_to_fetch().await?;
        // A flagged one has its marked row already.
        unknown.retain(|id| self.missing.is_adult(*id).is_none());
        // A page at a time, so that what has come stays when a later request fails.
        for ids in unknown.chunks(PAGE) {
            let found = self.anilist.by_ids(ids, Priority::Background).await?;
            self.missing.learn(ids, &found);
            self.database
                .put_listed_shows(&found.shows, unix_now())
                .await?;
            *changed |= !found.shows.is_empty();
            for id in found.adult {
                *changed |= self.forget_adult(id).await?;
            }
        }
        Ok(())
    }

    /// What is done wherever AniList is found to flag a show as adult. Whether the lists have
    /// lost a show by it.
    pub(crate) async fn forget_adult(&self, id: AnilistId) -> Result<bool, CatalogError> {
        let left = self.database.forget_flagged(id, unix_now()).await?;
        self.images.forget(id).await?;
        Ok(left)
    }

    /// Deletes every kept picture, at the user's word.
    pub async fn clear_images(&self) -> Result<(), CatalogError> {
        self.images.clear().await
    }

    /// Forgets what was fetched and is asked for again when it is needed: the shows that
    /// nothing of the user's refers to, the lists of the home screen and the times of openings.
    pub async fn clear_metadata(&self) -> Result<(), CatalogError> {
        self.database.prune_shows(i64::MAX).await?;
        self.forget_home_lists().await?;
        self.database.delete_skip_times().await?;
        Ok(())
    }

    /// What is done at start: rows and files that nothing uses are removed.
    pub async fn tidy(&self) {
        let cutoff = unix_now() - i64::try_from(KEPT_UNUSED.as_secs()).unwrap_or(i64::MAX);
        match self.database.prune_shows(cutoff).await {
            Ok(removed) => tracing::debug!(removed, "old show rows removed"),
            Err(error) => tracing::warn!(%error, "old show rows stay"),
        }
        self.images.sweep().await;
    }
}

#[cfg(test)]
#[path = "shows_test.rs"]
mod shows_test;
