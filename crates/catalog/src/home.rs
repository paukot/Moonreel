// SPDX-License-Identifier: GPL-3.0-or-later

//! What Home lists. Continue watching and the planned shows come from this computer alone, so
//! that AniList being away takes nothing from them. The two lists that come from AniList
//! (docs/08-metadata-and-trackers.md) keep which shows are on them under
//! `catalog.home_cache`, and what those are in `shows`.

use std::time::Duration;

use jiff::ZonedDateTime;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::{Airing, KnownShow, ShowData};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::anilist::Priority;
use crate::shows::{display_title, older_than};
use crate::{Catalog, CatalogError, ShowInfo};

const HOME_KEY: &str = "catalog.home_cache";
const TRENDING_LIFETIME: Duration = Duration::from_secs(3600);
const SEASON_LIFETIME: Duration = Duration::from_secs(6 * 3600);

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

#[derive(Debug, Default, Serialize, Deserialize)]
struct HomeCache {
    trending: Option<CachedList>,
    season: Option<CachedList>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CachedList {
    fetched_at: i64,
    ids: Vec<u32>,
    /// Which season the list is of. None for the trending list.
    #[serde(default)]
    season: Option<Season>,
}

/// A season as AniList names it, with its year.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Season {
    name: String,
    year: i32,
}

/// Winter is January to March, spring April to June, summer July to September, fall October
/// to December.
fn season_of(year: i32, month: u32) -> Season {
    let name = match month {
        1..=3 => "WINTER",
        4..=6 => "SPRING",
        7..=9 => "SUMMER",
        _ => "FALL",
    };
    Season {
        name: name.into(),
        year,
    }
}

/// By the date where the user is.
fn season_now() -> Season {
    let today = ZonedDateTime::now();
    season_of(today.year().into(), today.month().unsigned_abs().into())
}

fn trending_is_stale(cache: &HomeCache, now: i64) -> bool {
    cache
        .trending
        .as_ref()
        .is_none_or(|list| older_than(list.fetched_at, TRENDING_LIFETIME, now))
}

fn season_is_stale(cache: &HomeCache, season: &Season, now: i64) -> bool {
    cache.season.as_ref().is_none_or(|list| {
        list.season.as_ref() != Some(season) || older_than(list.fetched_at, SEASON_LIFETIME, now)
    })
}

impl Catalog {
    /// Asks nobody.
    pub async fn local_home(&self) -> Result<HomeLocal, CatalogError> {
        let days = self.settings.current().library_continue_days;
        let continued = self.database.continue_watching(days, unix_now()).await?;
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
        let cache = self.home_cache();
        let now = unix_now();
        let trending_stale = trending_is_stale(&cache, now);
        let season_stale = season_is_stale(&cache, &season_now(), now);
        Ok(CatalogHome {
            trending: self.list(cache.trending, trending_stale).await?,
            season: self.list(cache.season, season_stale).await?,
        })
    }

    /// Asks AniList, in one request, for the lists that are old.
    pub async fn refresh_home(&self) -> Result<(), CatalogError> {
        let mut cache = self.home_cache();
        let now = unix_now();
        let season = season_now();
        let trending = trending_is_stale(&cache, now);
        let of_season = season_is_stale(&cache, &season, now);
        if !trending && !of_season {
            return Ok(());
        }
        let asked = of_season.then_some((season.name.as_str(), season.year));
        let fetched = self
            .anilist
            .home(trending, asked, Priority::Visible)
            .await?;
        let now = unix_now();
        if let Some(shows) = fetched.trending {
            cache.trending = Some(self.keep(&shows, None, now).await?);
        }
        if let Some(shows) = fetched.season {
            cache.season = Some(self.keep(&shows, Some(season), now).await?);
        }
        let value = serde_json::to_value(cache)
            .map_err(|error| CatalogError::BadResponse(error.to_string()))?;
        self.settings.set(HOME_KEY, &value).await?;
        Ok(())
    }

    pub(crate) async fn forget_home_lists(&self) -> Result<(), CatalogError> {
        self.settings
            .set(HOME_KEY, &serde_json::Value::Null)
            .await?;
        Ok(())
    }

    async fn keep(
        &self,
        shows: &[ShowData],
        season: Option<Season>,
        now: i64,
    ) -> Result<CachedList, CatalogError> {
        self.database.put_listed_shows(shows, now).await?;
        Ok(CachedList {
            fetched_at: now,
            ids: shows.iter().map(|show| show.anilist_id.0).collect(),
            season,
        })
    }

    /// Nothing is cached where the value cannot be read.
    fn home_cache(&self) -> HomeCache {
        let value = self.settings.internal().home_cache.clone();
        serde_json::from_value(value).unwrap_or_default()
    }

    async fn list(
        &self,
        cached: Option<CachedList>,
        stale: bool,
    ) -> Result<HomeList, CatalogError> {
        let ids = cached.iter().flat_map(|list| &list.ids);
        let ids: Vec<AnilistId> = ids.copied().map(AnilistId).collect();
        // A row that has been removed since leaves a gap in the list.
        let shows = self.home_shows(&ids).await?;
        let shows = shows.into_iter().filter_map(|show| show.info).collect();
        Ok(HomeList {
            shows,
            fetched_at: cached.map(|list| list.fetched_at),
            stale,
        })
    }
}

#[cfg(test)]
#[path = "home_test.rs"]
mod home_test;
