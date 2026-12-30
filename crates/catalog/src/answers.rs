// SPDX-License-Identifier: GPL-3.0-or-later

//! Answers of AniList that are kept for a while whole: which shows were in them, and what else
//! they said (docs/07-data-and-storage.md, Caches and their limits). What the shows are is kept
//! in `shows`, so that it is never older here than elsewhere.

use std::time::Duration;

use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::{LibraryStatus, ShowData};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::anilist::{
    AnilistClient, CharacterInfo, DiscoverQuery, Filters, ListedShow, Priority, ShowSet, StaffInfo,
    StudioInfo, VoicedCharacter, WorksSort,
};
use crate::cards::{CardOf, ShowCard};
use crate::results::or_default;
use crate::shows::older_than;
use crate::{Catalog, CatalogError};

const HOUR: Duration = Duration::from_secs(3600);
const WEEK: Duration = HOUR.saturating_mul(7 * 24);
/// The most a schedule covers: a week, and the hour a change of the clocks can add to it.
const LONGEST_SCHEDULE: i64 = 7 * 24 * 3600 + 3600;
/// Fifty airings each. A week has about two hundred.
const SCHEDULE_PAGES: u32 = 8;

/// One page of the filtered catalog.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct DiscoverPage {
    pub shows: Vec<ShowCard>,
    pub current_page: u32,
    pub has_next_page: bool,
    /// About how many shows there are on all pages.
    pub total: u32,
}

/// What airs between two times, by time. A show with two episodes in it is there twice.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct CatalogSchedule {
    pub shows: Vec<ShowCard>,
    pub fetched_at: i64,
    /// AniList could not be asked for a newer one.
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct StudioPage {
    pub studio: StudioInfo,
    pub shows: Vec<ShowCard>,
}

/// `shows` has those that the roles and works name, each once.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct StaffPage {
    pub staff: StaffInfo,
    pub shows: Vec<ShowCard>,
}

/// `shows` has those that the roles name, each once.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct CharacterPage {
    pub character: CharacterInfo,
    pub shows: Vec<ShowCard>,
}

/// The numbers of the page of a discover answer: its own, whether there is another, and the
/// count of all shows.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Paging {
    current: u32,
    more: bool,
    total: u32,
}

/// An answer as it is kept.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Kept<T> {
    pub about: T,
    pub shows: Vec<CardOf>,
}

/// The same text for the same question, of a length that suits a key.
pub(crate) fn fingerprint(of: &impl Serialize) -> String {
    hex::encode(Sha256::digest(serde_json::json!(of).to_string()))
}

impl Catalog {
    /// Keeps an answer, and what it says of its shows.
    pub(crate) async fn keep<T: Serialize>(
        &self,
        key: &str,
        about: T,
        listed: Vec<ListedShow>,
    ) -> Result<Kept<T>, CatalogError> {
        let now = unix_now();
        let shows = listed.iter().map(|listed| CardOf {
            id: listed.show.anilist_id,
            airing: listed.airing,
        });
        let kept = Kept {
            about,
            shows: shows.collect(),
        };
        let listed: Vec<ShowData> = listed.into_iter().map(|listed| listed.show).collect();
        self.database.put_listed_shows(&listed, now).await?;
        self.database.put_answer(key, &kept, now).await?;
        Ok(kept)
    }

    /// The kept answer while it is younger than `lifetime`, else a new one. When that cannot be
    /// had, the old one is better than none. With when it was fetched.
    async fn answer<T: Serialize + DeserializeOwned>(
        &self,
        key: &str,
        lifetime: Duration,
        ask: impl AsyncFnOnce(&AnilistClient) -> Result<(T, Vec<ListedShow>), CatalogError>,
    ) -> Result<(Kept<T>, i64), CatalogError> {
        let old = or_default(self.database.answer::<Kept<T>>(key).await);
        if let Some((kept, at)) = old
            && !older_than(at, lifetime, unix_now())
        {
            return Ok((kept, at));
        }
        match ask(&self.anilist).await {
            Ok((about, listed)) => Ok((self.keep(key, about, listed).await?, unix_now())),
            Err(error) => {
                let old = or_default(self.database.answer::<Kept<T>>(key).await);
                old.ok_or(error)
            }
        }
    }

    /// One page of the filtered catalog, kept for an hour.
    pub async fn discover(&self, filter: &DiscoverQuery) -> Result<DiscoverPage, CatalogError> {
        let only = self.shows_of(filter).await?;
        if only == ShowSet::These(Vec::new()) {
            return Ok(DiscoverPage {
                shows: Vec::new(),
                current_page: 1,
                has_next_page: false,
                total: 0,
            });
        }
        let key = format!("discover:{}", fingerprint(&(filter, &only)));
        let asking = self.answer(&key, HOUR, async |anilist| {
            let found = anilist.discover(filter, &only, Priority::Visible).await?;
            let paging = Paging {
                current: found.current_page,
                more: found.has_next_page,
                total: found.total,
            };
            Ok((paging, listed(found.shows)))
        });
        let (kept, _) = asking.await?;
        Ok(DiscoverPage {
            shows: self.listed_cards(&kept.shows).await?,
            current_page: kept.about.current,
            has_next_page: kept.about.more,
            total: kept.about.total,
        })
    }

    /// What the filters that AniList knows nothing of leave.
    async fn shows_of(&self, filter: &DiscoverQuery) -> Result<ShowSet, CatalogError> {
        let on_disk = match filter.on_disk {
            true => Some(self.database.shows_on_disk().await?),
            false => None,
        };
        let in_list = match filter.in_list {
            Some(_) => self.database.shows_on(&LibraryStatus::ALL).await?,
            None => Vec::new(),
        };
        let mut only = match (on_disk, filter.in_list) {
            (None, None) => return Ok(ShowSet::All),
            (Some(ids), None) => ShowSet::These(ids),
            (Some(mut ids), Some(wanted)) => {
                ids.retain(|id| in_list.contains(id) == wanted);
                ShowSet::These(ids)
            }
            (None, Some(true)) => ShowSet::These(in_list),
            (None, Some(false)) => ShowSet::Without(in_list),
        };
        // So that a list in another order is the same question.
        if let ShowSet::These(ids) | ShowSet::Without(ids) = &mut only {
            ids.sort_unstable();
        }
        Ok(only)
    }

    /// What the catalog can be filtered by, kept for a week.
    pub async fn filters(&self) -> Result<Filters, CatalogError> {
        let asking = self.answer("filters", WEEK, async |anilist| {
            Ok((anilist.filters(Priority::Visible).await?, Vec::new()))
        });
        Ok(asking.await?.0.about)
    }

    /// What airs from one time until before another, a week at most, kept for an hour.
    pub async fn schedule(&self, from: i64, to: i64) -> Result<CatalogSchedule, CatalogError> {
        let to = to.clamp(from, from.saturating_add(LONGEST_SCHEDULE));
        let key = format!("schedule:{from}:{to}");
        let asking = self.answer(&key, HOUR, async |anilist| {
            let found = anilist.schedule(from, to, SCHEDULE_PAGES, Priority::Visible);
            Ok(((), found.await?))
        });
        let (kept, fetched_at) = asking.await?;
        Ok(CatalogSchedule {
            shows: self.listed_cards(&kept.shows).await?,
            fetched_at,
            stale: older_than(fetched_at, HOUR, unix_now()),
        })
    }

    /// A studio with one page of its shows, kept for a week.
    pub async fn studio(
        &self,
        id: u32,
        page: u32,
        sort: WorksSort,
    ) -> Result<StudioPage, CatalogError> {
        let key = format!("studio:{id}:{page}:{sort:?}");
        let asking = self.answer(&key, WEEK, async |anilist| {
            let (about, shows) = anilist.studio(id, page, sort, Priority::Visible).await?;
            Ok((about, listed(shows)))
        });
        let (kept, _) = asking.await?;
        Ok(StudioPage {
            studio: kept.about,
            shows: self.listed_cards(&kept.shows).await?,
        })
    }

    /// Someone who works on shows, with one page of those, kept for a week.
    pub async fn staff(
        &self,
        id: u32,
        page: u32,
        sort: WorksSort,
    ) -> Result<StaffPage, CatalogError> {
        let key = format!("staff:{id}:{page}:{sort:?}");
        let asking = self.answer(&key, WEEK, async |anilist| {
            let (about, shows) = anilist.staff(id, page, sort, Priority::Visible).await?;
            Ok((about, listed(shows)))
        });
        let (kept, _) = asking.await?;
        Ok(StaffPage {
            staff: kept.about,
            shows: self.listed_cards(&kept.shows).await?,
        })
    }

    /// A character with one page of its shows, kept for a week.
    pub async fn character(
        &self,
        id: u32,
        page: u32,
        sort: WorksSort,
    ) -> Result<CharacterPage, CatalogError> {
        let key = format!("character:{id}:{page}:{sort:?}");
        let asking = self.answer(&key, WEEK, async |anilist| {
            let (about, shows) = anilist.character(id, page, sort, Priority::Visible).await?;
            Ok((about, listed(shows)))
        });
        let (kept, _) = asking.await?;
        Ok(CharacterPage {
            character: kept.about,
            shows: self.listed_cards(&kept.shows).await?,
        })
    }

    /// The characters of a show with their voices in every language, kept for a week.
    pub async fn cast(&self, id: AnilistId) -> Result<Vec<VoicedCharacter>, CatalogError> {
        let key = format!("cast:{}", id.0);
        let asking = self.answer(&key, WEEK, async |anilist| {
            Ok((anilist.cast(id, Priority::Visible).await?, Vec::new()))
        });
        Ok(asking.await?.0.about)
    }
}

fn listed(shows: Vec<ShowData>) -> Vec<ListedShow> {
    let listed = shows
        .into_iter()
        .map(|show| ListedShow { show, airing: None });
    listed.collect()
}
