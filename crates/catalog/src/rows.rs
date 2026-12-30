// SPDX-License-Identifier: GPL-3.0-or-later

//! The named rows of Home (docs/08-metadata-and-trackers.md, Rows). Those about this computer
//! are worked out each time and ask nobody. AniList's are kept, and asked for again together.

use std::collections::HashSet;
use std::fmt;
use std::time::Duration;

use jiff::ZonedDateTime;
use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::{ContinueShow, LibraryStatus, TrackerKind};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::json;
use ts_rs::TS;

use crate::anilist::{LISTS_AT_ONCE, ListQuery, PAGE, Priority};
use crate::answers::{Kept, fingerprint};
use crate::cards::{CardOf, ShowCard};
use crate::results::or_default;
use crate::shows::older_than;
use crate::{Catalog, CatalogError, HomeShow};

const HOUR: Duration = Duration::from_secs(3600);
const TOP: usize = 10;
/// The most a row about this computer holds.
const LOCAL_COUNT: usize = 20;
/// A completed show may be watched again when it was not for this long.
const REWATCH_AFTER: i64 = 90 * 24 * 3600;
/// How many shows and genres stand for what the user likes.
const LAST_WATCHED: u32 = 2;
const LIKED_GENRES: u32 = 3;
/// How many of the best finished shows stand for what the user would like next.
const BEST_FINISHED: u32 = 8;

/// The name of a row, on the page `trending`, `because:1535`, `genre:Drama` or
/// `collection:Rainy days`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, TS)]
#[ts(export)]
#[ts(
    type = "\"continue\" | \"up_next\" | \"new_on_disk\" | \"ready_to_start\" | \"rewatch\" | \"trending\" | \"top10\" | \"season\" | \"popular\" | \"upcoming\" | \"airing_today\" | \"franchise_next\" | \"recommended\" | \"favourites\" | \"favourites_on_disk\" | \"suggested\" | `because:${number}` | `genre:${string}` | `collection:${string}`"
)]
pub enum RowId {
    /// Shows in the middle of being watched.
    Continue,
    /// Shows on the Watching list, not in `Continue`, whose next episode is on disk.
    UpNext,
    /// The shows a file was added of last.
    NewOnDisk,
    /// Planned shows that are on disk.
    ReadyToStart,
    /// Completed shows that were not watched for a while.
    Rewatch,
    Trending,
    /// The first of `Trending`.
    Top10,
    Season,
    Popular,
    /// The next season.
    Upcoming,
    /// What airs today of the shows being watched or planned.
    AiringToday,
    /// Sequels of completed shows that are on no list but Planning.
    FranchiseNext,
    /// What is recommended beside the finished shows that were scored highest, of what is on no
    /// list.
    Recommended,
    /// The favourite shows of the AniList account.
    Favourites,
    /// Those that are on this computer.
    FavouritesOnDisk,
    /// What MyAnimeList suggests to the user, of what is on no list.
    Suggested,
    /// What is recommended beside a show, of what is on no list but Planning.
    Because(AnilistId),
    Genre(String),
    /// One of the user's own lists.
    Collection(String),
}

impl fmt::Display for RowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Continue => "continue",
            Self::UpNext => "up_next",
            Self::NewOnDisk => "new_on_disk",
            Self::ReadyToStart => "ready_to_start",
            Self::Rewatch => "rewatch",
            Self::Trending => "trending",
            Self::Top10 => "top10",
            Self::Season => "season",
            Self::Popular => "popular",
            Self::Upcoming => "upcoming",
            Self::AiringToday => "airing_today",
            Self::FranchiseNext => "franchise_next",
            Self::Recommended => "recommended",
            Self::Favourites => "favourites",
            Self::FavouritesOnDisk => "favourites_on_disk",
            Self::Suggested => "suggested",
            Self::Because(id) => return write!(f, "because:{}", id.0),
            Self::Genre(genre) => return write!(f, "genre:{genre}"),
            Self::Collection(name) => return write!(f, "collection:{name}"),
        })
    }
}

impl Serialize for RowId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for RowId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::try_from(String::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

impl TryFrom<String> for RowId {
    type Error = String;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        let named = [
            Self::Continue,
            Self::UpNext,
            Self::NewOnDisk,
            Self::ReadyToStart,
            Self::Rewatch,
            Self::Trending,
            Self::Top10,
            Self::Season,
            Self::Popular,
            Self::Upcoming,
            Self::AiringToday,
            Self::FranchiseNext,
            Self::Recommended,
            Self::Favourites,
            Self::FavouritesOnDisk,
            Self::Suggested,
        ];
        if let Some(id) = named.into_iter().find(|id| id.to_string() == name) {
            return Ok(id);
        }
        let of = match name.split_once(':') {
            Some(("because", id)) => id.parse().ok().map(|id| Self::Because(AnilistId(id))),
            Some(("genre", genre)) if !genre.is_empty() => Some(Self::Genre(genre.into())),
            Some(("collection", name)) if !name.is_empty() => Some(Self::Collection(name.into())),
            _ => None,
        };
        of.ok_or_else(|| format!("there is no row {name}"))
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct CatalogRow {
    pub id: RowId,
    pub shows: Vec<ShowCard>,
    /// None for a row that AniList was not asked for.
    pub fetched_at: Option<i64>,
    /// Whether asking AniList again is due.
    pub stale: bool,
}

/// What the rows can be of that are not the same for everyone.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct CatalogTaste {
    /// The shows an episode was watched of last.
    pub because: Vec<HomeShow>,
    /// The genres watched most.
    pub genres: Vec<String>,
    /// The user's own lists that have a show in them, by name.
    pub collections: Vec<String>,
    /// The trackers with an account, which some rows need.
    pub trackers: Vec<TrackerKind>,
}

/// Winter is January to March, spring April to June, summer July to September, fall October
/// to December.
fn season_of(year: i32, month: u32) -> (&'static str, i32) {
    let name = match month {
        1..=3 => "WINTER",
        4..=6 => "SPRING",
        7..=9 => "SUMMER",
        _ => "FALL",
    };
    (name, year)
}

fn season_after((name, year): (&'static str, i32)) -> (&'static str, i32) {
    match name {
        "WINTER" => ("SPRING", year),
        "SPRING" => ("SUMMER", year),
        "SUMMER" => ("FALL", year),
        _ => ("WINTER", year + 1),
    }
}

/// By the date where the user is.
fn season_now() -> (&'static str, i32) {
    let today = ZonedDateTime::now();
    season_of(today.year().into(), today.month().unsigned_abs().into())
}

/// The start of today where the user is, and of tomorrow.
fn today() -> Option<(i64, i64)> {
    let start = ZonedDateTime::now().start_of_day().ok()?;
    let end = start.tomorrow().ok()?.start_of_day().ok()?;
    Some((start.timestamp().as_second(), end.timestamp().as_second()))
}

/// What a kept list was the answer to. For another question it is out of date at once: another
/// season, another day, or shows that were put on a list since.
fn question(of: &ListQuery) -> String {
    let sorted = |ids: &[AnilistId]| {
        let mut ids = ids.to_vec();
        ids.sort_unstable();
        ids
    };
    match of {
        ListQuery::Season { name, year } | ListQuery::Upcoming { name, year } => {
            format!("{name} {year}")
        }
        ListQuery::Sequels(ids) | ListQuery::Recommended(ids) => fingerprint(&sorted(ids)),
        ListQuery::Airing { from, to, ids } => fingerprint(&json!([from, to, sorted(ids)])),
        // The key of the row says it.
        ListQuery::Trending | ListQuery::Popular | ListQuery::Genre(_) | ListQuery::Because(_) => {
            String::new()
        }
    }
}

fn lifetime(of: &ListQuery) -> Duration {
    match of {
        ListQuery::Trending | ListQuery::Airing { .. } => HOUR,
        _ => HOUR.saturating_mul(6),
    }
}

/// Where a row stands before its cards are made.
struct Standing {
    shows: Vec<CardOf>,
    fetched_at: Option<i64>,
    stale: bool,
}

impl Standing {
    fn local(ids: Vec<AnilistId>) -> Self {
        Self {
            shows: ids.into_iter().map(CardOf::from).collect(),
            fetched_at: None,
            stale: false,
        }
    }
}

impl Catalog {
    /// These rows as they are known, in their order. Asks nobody.
    pub async fn rows(&self, ids: &[RowId]) -> Result<Vec<CatalogRow>, CatalogError> {
        let mut standings = Vec::with_capacity(ids.len());
        for id in ids {
            standings.push(self.standing(id).await?);
        }
        // All cards at once: they cost as many queries as those of one row.
        let all = standings.iter().flat_map(|row| &row.shows);
        let all: Vec<CardOf> = all.copied().collect();
        let mut cards = self.cards(&all).await?.into_iter();
        let rows = ids.iter().zip(standings).map(|(id, row)| {
            let shows = cards.by_ref().take(row.shows.len());
            CatalogRow {
                shows: shows.filter(|card| belongs(id, card)).collect(),
                id: id.clone(),
                fetched_at: row.fetched_at,
                stale: row.stale,
            }
        });
        Ok(rows.collect())
    }

    /// Asks AniList for those of these rows that are old, in as few requests as it takes. The
    /// lists of one request stay when a later one fails.
    pub async fn refresh_rows(
        &self,
        ids: &[RowId],
        priority: Priority,
    ) -> Result<(), CatalogError> {
        let mut due: Vec<(String, ListQuery)> = Vec::new();
        for id in ids {
            let Some(query) = self.list_of(id).await? else {
                continue;
            };
            let key = key(id);
            if due.iter().all(|(other, _)| *other != key) && self.kept(&key, &query).await.1 {
                due.push((key, query));
            }
        }
        for due in due.chunks(LISTS_AT_ONCE) {
            let asked: Vec<ListQuery> = due.iter().map(|(_, query)| query.clone()).collect();
            let lists = self.anilist.lists(&asked, priority).await?;
            for ((key, query), listed) in due.iter().zip(lists) {
                self.keep(key, question(query), listed).await?;
            }
        }
        Ok(())
    }

    /// What the rows about the user's taste can be of. Asks nobody.
    pub async fn taste(&self) -> Result<CatalogTaste, CatalogError> {
        let shows = self.database.last_watched_shows(LAST_WATCHED).await?;
        Ok(CatalogTaste {
            because: self.home_shows(&shows).await?,
            genres: self.database.watched_genres(LIKED_GENRES).await?,
            collections: self
                .database
                .collections()
                .await?
                .into_iter()
                .filter(|one| one.shows > 0)
                .map(|one| one.name)
                .collect(),
            trackers: self
                .database
                .tracker_accounts_list()
                .await?
                .into_iter()
                .map(|account| account.tracker)
                .collect(),
        })
    }

    async fn standing(&self, id: &RowId) -> Result<Standing, CatalogError> {
        let mut row = match id {
            RowId::Continue => {
                let shows = self.continued().await?;
                let shows = shows.into_iter().map(|show| CardOf {
                    id: show.anilist_id,
                    airing: show.awaited,
                });
                return Ok(Standing {
                    shows: shows.collect(),
                    fetched_at: None,
                    stale: false,
                });
            }
            RowId::UpNext => Standing::local(self.next_on_disk().await?),
            RowId::NewOnDisk => Standing::local(self.database.shows_on_disk().await?),
            RowId::ReadyToStart => {
                let on_disk = self.database.shows_on_disk().await?;
                let on_disk: HashSet<AnilistId> = on_disk.into_iter().collect();
                let mut planned = self.database.planned_shows().await?;
                planned.retain(|id| on_disk.contains(id));
                Standing::local(planned)
            }
            RowId::Favourites => {
                let shows = self.database.favourite_shows().await?;
                return Ok(Standing::local(shows));
            }
            RowId::FavouritesOnDisk => {
                let on_disk = self.database.shows_on_disk().await?;
                let on_disk: HashSet<AnilistId> = on_disk.into_iter().collect();
                let mut shows = self.database.favourite_shows().await?;
                shows.retain(|id| on_disk.contains(id));
                Standing::local(shows)
            }
            RowId::Suggested => Standing::local(self.database.suggested_shows().await?),
            RowId::Rewatch => {
                let before = unix_now() - REWATCH_AFTER;
                let count = u32::try_from(LOCAL_COUNT).unwrap_or(u32::MAX);
                Standing::local(self.database.shows_to_rewatch(before, count).await?)
            }
            RowId::Collection(name) => {
                let listed = self.database.collection_list(name).await?;
                Standing::local(listed.entries.iter().map(|one| one.anilist_id).collect())
            }
            _ => {
                let Some(query) = self.list_of(id).await? else {
                    // Without shows to ask about there is nothing to come.
                    return Ok(Standing::local(Vec::new()));
                };
                let (kept, stale) = self.kept(&key(id), &query).await;
                let (mut shows, fetched_at) = match kept {
                    Some((kept, at)) => (kept.shows, Some(at)),
                    None => (Vec::new(), None),
                };
                if *id == RowId::Top10 {
                    shows.truncate(TOP);
                }
                return Ok(Standing {
                    shows,
                    fetched_at,
                    stale,
                });
            }
        };
        row.shows.truncate(LOCAL_COUNT);
        Ok(row)
    }

    pub(crate) async fn continued(&self) -> Result<Vec<ContinueShow>, CatalogError> {
        let days = self.settings.current().library_continue_days;
        Ok(self.database.continue_watching(days, unix_now()).await?)
    }

    async fn next_on_disk(&self) -> Result<Vec<AnilistId>, CatalogError> {
        let continued = self.continued().await?;
        let lists = [LibraryStatus::Watching, LibraryStatus::Rewatching];
        let mut shows = self.database.shows_on(&lists).await?;
        shows.retain(|id| continued.iter().all(|show| show.anilist_id != *id));
        let on_disk = self.database.episodes_on_disk(&shows).await?;
        let next = self.database.up_next(&shows, unix_now()).await?;
        let next = next.into_iter().filter_map(|show| {
            let episode = show.next?.episode;
            on_disk
                .contains_key(&(show.anilist_id, episode))
                .then_some(show.anilist_id)
        });
        Ok(next.collect())
    }

    /// What AniList is asked for a row. None for one about this computer, and where there is no
    /// show to ask about.
    async fn list_of(&self, id: &RowId) -> Result<Option<ListQuery>, CatalogError> {
        Ok(Some(match id {
            RowId::Trending | RowId::Top10 => ListQuery::Trending,
            RowId::Popular => ListQuery::Popular,
            RowId::Season => {
                let (name, year) = season_now();
                ListQuery::Season { name, year }
            }
            RowId::Upcoming => {
                let (name, year) = season_after(season_now());
                ListQuery::Upcoming { name, year }
            }
            RowId::Because(id) => ListQuery::Because(*id),
            RowId::Genre(genre) => ListQuery::Genre(genre.clone()),
            RowId::FranchiseNext => {
                let mut ids = self.database.shows_on(&[LibraryStatus::Completed]).await?;
                ids.truncate(PAGE);
                if ids.is_empty() {
                    return Ok(None);
                }
                ListQuery::Sequels(ids)
            }
            RowId::Recommended => {
                let ids = self.database.best_finished_shows(BEST_FINISHED).await?;
                if ids.is_empty() {
                    return Ok(None);
                }
                ListQuery::Recommended(ids)
            }
            RowId::AiringToday => {
                let lists = [LibraryStatus::Watching, LibraryStatus::Planning];
                let ids = self.database.shows_on(&lists).await?;
                let Some((from, to)) = today().filter(|_| !ids.is_empty()) else {
                    return Ok(None);
                };
                ListQuery::Airing { from, to, ids }
            }
            RowId::Continue
            | RowId::UpNext
            | RowId::NewOnDisk
            | RowId::ReadyToStart
            | RowId::Rewatch
            | RowId::Favourites
            | RowId::FavouritesOnDisk
            | RowId::Suggested
            | RowId::Collection(_) => return Ok(None),
        }))
    }

    /// What is kept for a row, also when it is old, with when it was fetched, and whether asking
    /// again is due.
    async fn kept(&self, key: &str, query: &ListQuery) -> (Option<(Kept<String>, i64)>, bool) {
        let kept = or_default(self.database.answer::<Kept<String>>(key).await);
        let Some((kept, at)) = kept else {
            return (None, true);
        };
        let same = kept.about == question(query);
        let stale = !same || older_than(at, lifetime(query), unix_now());
        (Some((kept, at)), stale)
    }
}

/// `Top10` is a part of another row, and kept with that.
fn key(id: &RowId) -> String {
    match id {
        RowId::Top10 => format!("row:{}", RowId::Trending),
        id => format!("row:{id}"),
    }
}

/// Whether a show still belongs into a row: what the user has done since may say otherwise.
fn belongs(id: &RowId, card: &ShowCard) -> bool {
    let is_new = matches!(card.status, None | Some(LibraryStatus::Planning));
    let info = card.show.info.as_ref();
    match id {
        RowId::Continue
        | RowId::UpNext
        | RowId::NewOnDisk
        | RowId::ReadyToStart
        | RowId::Rewatch
        | RowId::FavouritesOnDisk => true,
        RowId::Recommended | RowId::Suggested => card.status.is_none() && info.is_some(),
        RowId::Because(_) => is_new && info.is_some(),
        // Before it is out there is nothing to go on with.
        RowId::FranchiseNext => {
            is_new
                && info.is_some_and(|info| info.data.status.as_deref() != Some("NOT_YET_RELEASED"))
        }
        RowId::AiringToday => {
            let still = [LibraryStatus::Watching, LibraryStatus::Planning];
            let today = today().zip(card.airing);
            info.is_some()
                && card.status.is_some_and(|status| still.contains(&status))
                && today.is_some_and(|((from, to), airing)| (from..to).contains(&airing.at))
        }
        _ => info.is_some(),
    }
}

#[cfg(test)]
#[path = "rows_test.rs"]
mod rows_test;
