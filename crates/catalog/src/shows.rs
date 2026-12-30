// SPDX-License-Identifier: GPL-3.0-or-later

//! The show cache and its lifetimes (docs/07-data-and-storage.md, Caches and their limits).

use std::time::Duration;

use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::settings::TitleLanguage;
use moonreel_storage::{ShowData, StoredShow};
use serde::Serialize;
use tokio::time::{MissedTickBehavior, interval};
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
/// How often it is looked whether a next airing may be out of date.
const AIRINGS_EVERY: Duration = HOUR;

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

    /// What to call a show of which nothing is at hand. AniList is not asked.
    pub async fn stored_title(&self, id: AnilistId) -> Result<String, CatalogError> {
        let shows = self.home_shows(&[id]).await?;
        Ok(shows
            .into_iter()
            .next()
            .map_or_else(String::new, |show| show.title))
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
    /// when AniList answers again after a request that failed. Once an hour it also asks when the
    /// next episodes of the shows being watched air. It does not end, and it is for one task, so
    /// that the same is never asked twice at once. `told` is called when the lists show something
    /// else.
    pub async fn keep_described(&self, told: impl Fn()) {
        let mut airings = interval(AIRINGS_EVERY);
        // After the computer was asleep, one look is enough.
        airings.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            if self.fetch_missing().await {
                told();
            }
            tokio::select! {
                () = self.added.notified() => {}
                () = self.anilist.recovered() => {}
                _ = airings.tick() => {
                    if self.fetch_airings().await {
                        told();
                    }
                }
            }
        }
    }

    /// Asks AniList, in the background, when the next episodes of the shows being watched air,
    /// for those where what is known of it may be out of date. Whether the lists show something
    /// else by this.
    pub async fn fetch_airings(&self) -> bool {
        let mut changed = false;
        let asking = async {
            let ids = self.database.airings_to_fetch(unix_now()).await?;
            self.ask_about(ids, &mut changed).await
        };
        if let Err(error) = asking.await {
            tracing::info!(%error, "the next airings may be out of date");
        }
        changed
    }

    /// Asks AniList, in the background, for the shows the library names that it has not
    /// described: an import brings them in with a title at most. Whether the lists show
    /// something else by this. What cannot be asked now stays to be asked.
    pub async fn fetch_missing(&self) -> bool {
        let mut changed = false;
        let asking = async {
            let ids = self.database.shows_to_fetch().await?;
            self.ask_about(ids, &mut changed).await
        };
        if let Err(error) = asking.await {
            tracing::info!(%error, "shows of the library are not described yet");
        }
        changed
    }

    async fn ask_about(
        &self,
        mut ids: Vec<AnilistId>,
        changed: &mut bool,
    ) -> Result<(), CatalogError> {
        // A flagged one has its marked row already.
        ids.retain(|id| self.missing.is_adult(*id).is_none());
        // A page at a time, so that what has come stays when a later request fails.
        for ids in ids.chunks(PAGE) {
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
    /// nothing of the user's refers to, the kept answers and the times of openings.
    pub async fn clear_metadata(&self) -> Result<(), CatalogError> {
        self.database.prune_shows(i64::MAX).await?;
        self.database.prune_answers(i64::MAX).await?;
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
        if let Err(error) = self.database.prune_answers(cutoff).await {
            tracing::warn!(%error, "old answers stay");
        }
        self.images.sweep().await;
    }
}

#[cfg(test)]
#[path = "shows_test.rs"]
mod shows_test;
