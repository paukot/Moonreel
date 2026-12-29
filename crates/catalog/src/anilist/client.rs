// SPDX-License-Identifier: GPL-3.0-or-later

//! AniList's GraphQL endpoint, behind the limiter.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use moonreel_common::http::{Connection, HttpError, Response, StatusCode, header};
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_storage::ShowData;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tokio::sync::{Notify, watch};
use tokio::time::Instant;
use ts_rs::TS;

use super::limiter::{Limiter, Priority};
use super::model::Media;
use super::queries;
use crate::CatalogError;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// What a 429 without `Retry-After` stands for.
const DEFAULT_WAIT: Duration = Duration::from_secs(60);
const LONGEST_WAIT: Duration = Duration::from_secs(3600);
/// With this many requests left or fewer, AniList is left alone for a minute: the longest its
/// window can still run.
const FEW_LEFT: u32 = 3;
const PAUSE_WHEN_FEW_ARE_LEFT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct AnilistClient {
    connection: Connection,
    endpoint: String,
    limiter: Limiter,
    /// When nobody waits for the answers any more.
    deadline: Option<Instant>,
    /// Shared by every copy of the client.
    reach: watch::Sender<bool>,
    /// Set by a request that failed, until one is answered again.
    failed: Arc<AtomicBool>,
    /// Told when that happens.
    recovered: Arc<Notify>,
}

/// What AniList said about some IDs. It has none of those that are missing here.
#[derive(Debug, Default)]
pub struct ShowsById {
    pub shows: Vec<ShowData>,
    /// Those it flags as adult.
    pub adult: Vec<AnilistId>,
}

/// The lists of Home that were asked for.
#[derive(Debug, Default)]
pub struct HomeShows {
    pub trending: Option<Vec<ShowData>>,
    pub season: Option<Vec<ShowData>>,
}

/// Filter parameters for Miruro-style AniList Discover queries.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiscoverQuery {
    pub search: Option<String>,
    pub genre: Option<String>,
    pub season: Option<String>,
    pub year: Option<i32>,
    pub format: Option<String>,
    pub status: Option<String>,
    pub sort: Option<String>,
    pub page: Option<u32>,
}

#[derive(Debug, Default)]
pub struct DiscoverShows {
    pub shows: Vec<ShowData>,
    pub current_page: u32,
    pub has_next_page: bool,
    pub total: u32,
}

#[derive(Deserialize)]
struct Answer<T> {
    data: Option<T>,
    #[serde(default)]
    errors: Vec<GraphQlError>,
}

#[derive(Deserialize)]
struct GraphQlError {
    message: String,
    status: Option<u16>,
}

#[derive(Deserialize)]
struct PageOfMedia {
    media: Vec<Media>,
}

impl PageOfMedia {
    fn shows(self) -> Vec<ShowData> {
        self.media
            .into_iter()
            .filter_map(Media::into_show)
            .collect()
    }
}

impl AnilistClient {
    pub fn new(connection: Connection, endpoint: String, limiter: Limiter) -> Self {
        Self {
            connection,
            endpoint,
            limiter,
            deadline: None,
            reach: watch::Sender::new(true),
            failed: Arc::default(),
            recovered: Arc::default(),
        }
    }

    /// Every report of whether a request got to AniList, also one that says what the last one
    /// said.
    pub fn reach(&self) -> watch::Receiver<bool> {
        self.reach.subscribe()
    }

    /// Completes when AniList answers a request after one that failed, whether it did not get
    /// there or got no answer to use. Also when that was before the call. For one waiter.
    pub async fn recovered(&self) {
        self.recovered.notified().await;
    }

    /// The same client for answers that are of no use after `deadline`. While AniList has asked
    /// for a pause that lasts longer, it fails at once.
    pub fn until(&self, deadline: Instant) -> Self {
        Self {
            deadline: Some(deadline),
            ..self.clone()
        }
    }

    /// One show with what its page needs. None for an adult entry.
    pub async fn detail(
        &self,
        id: AnilistId,
        priority: Priority,
    ) -> Result<Option<ShowData>, CatalogError> {
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Media")]
            media: Option<Media>,
        }
        let data: Data = self
            .ask(&queries::detail(), json!({ "id": id.0 }), priority)
            .await?;
        Ok(data.media.ok_or(CatalogError::NotFound)?.into_show())
    }

    pub async fn by_ids(
        &self,
        ids: &[AnilistId],
        priority: Priority,
    ) -> Result<ShowsById, CatalogError> {
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Page")]
            page: PageOfMedia,
        }
        let mut found = ShowsById::default();
        for ids in ids.chunks(queries::PAGE) {
            let data: Data = self
                .ask(&queries::by_ids(), json!({ "ids": ids }), priority)
                .await?;
            for media in data.page.media {
                let id = media.id();
                match media.into_show() {
                    Some(show) => found.shows.push(show),
                    None => found.adult.push(id),
                }
            }
        }
        Ok(found)
    }

    /// The shows AniList has for some MyAnimeList IDs. An adult entry is left out, and so is
    /// an ID that AniList does not know.
    pub async fn by_mal_ids(
        &self,
        ids: &[MalId],
        priority: Priority,
    ) -> Result<Vec<ShowData>, CatalogError> {
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Page")]
            page: PageOfMedia,
        }
        let mut found = Vec::new();
        for ids in ids.chunks(queries::PAGE) {
            let data: Data = self
                .ask(&queries::by_mal_ids(), json!({ "ids": ids }), priority)
                .await?;
            found.extend(data.page.shows());
        }
        Ok(found)
    }

    /// The candidates for each title, in the order of the titles.
    pub async fn by_titles(
        &self,
        titles: &[String],
        priority: Priority,
    ) -> Result<Vec<Vec<ShowData>>, CatalogError> {
        let mut found = Vec::with_capacity(titles.len());
        for titles in titles.chunks(queries::TITLES_AT_ONCE) {
            let variables: Map<String, Value> = titles
                .iter()
                .enumerate()
                .map(|(at, title)| (format!("t{at}"), json!(title)))
                .collect();
            let mut data: HashMap<String, PageOfMedia> = self
                .ask(
                    &queries::by_titles(titles.len()),
                    variables.into(),
                    priority,
                )
                .await?;
            for at in 0..titles.len() {
                let page = data.remove(&format!("q{at}"));
                let page = page.ok_or_else(|| bad("a title search has no answer"))?;
                found.push(page.shows());
            }
        }
        Ok(found)
    }

    /// The trending shows, those of a season, or both, in one request. `season` is AniList's
    /// name of it and the year.
    pub async fn home(
        &self,
        trending: bool,
        season: Option<(&str, i32)>,
        priority: Priority,
    ) -> Result<HomeShows, CatalogError> {
        #[derive(Deserialize)]
        struct Data {
            trending: Option<PageOfMedia>,
            season: Option<PageOfMedia>,
        }
        let variables = match season {
            Some((season, year)) => json!({ "season": season, "year": year }),
            None => json!({}),
        };
        let query = queries::home(trending, season.is_some());
        let data: Data = self.ask(&query, variables, priority).await?;
        let shows = HomeShows {
            trending: data.trending.map(PageOfMedia::shows),
            season: data.season.map(PageOfMedia::shows),
        };
        if (trending && shows.trending.is_none()) || (season.is_some() && shows.season.is_none()) {
            return Err(bad("a list that was asked for has no answer"));
        }
        Ok(shows)
    }

    /// Filtered catalog discovery via AniList.
    pub async fn discover(
        &self,
        filter: &DiscoverQuery,
        priority: Priority,
    ) -> Result<DiscoverShows, CatalogError> {
        #[derive(Deserialize)]
        struct PageInfo {
            #[serde(rename = "currentPage")]
            current_page: Option<u32>,
            #[serde(rename = "hasNextPage")]
            has_next_page: Option<bool>,
            total: Option<u32>,
        }
        #[derive(Deserialize)]
        struct DiscoverPage {
            #[serde(rename = "pageInfo")]
            page_info: Option<PageInfo>,
            media: Vec<Media>,
        }
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Page")]
            page: DiscoverPage,
        }
        let sort = match filter.sort.as_deref() {
            Some("popularity") => vec!["POPULARITY_DESC"],
            Some("score") => vec!["SCORE_DESC"],
            Some("newest") => vec!["START_DATE_DESC"],
            Some("title") => vec!["TITLE_ENGLISH"],
            _ if filter
                .search
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty()) =>
            {
                vec!["SEARCH_MATCH"]
            }
            _ => vec!["TRENDING_DESC"],
        };
        let mut vars = serde_json::Map::new();
        vars.insert("page".into(), json!(filter.page.unwrap_or(1)));
        vars.insert("perPage".into(), json!(24));
        vars.insert("sort".into(), json!(sort));
        if let Some(search) = filter
            .search
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            vars.insert("search".into(), json!(search));
        }
        if let Some(genre) = filter.genre.as_deref().filter(|s| !s.is_empty()) {
            vars.insert("genre".into(), json!(genre));
        }
        if let Some(season) = filter.season.as_deref().filter(|s| !s.is_empty()) {
            vars.insert("season".into(), json!(season));
        }
        if let Some(year) = filter.year {
            vars.insert("seasonYear".into(), json!(year));
        }
        if let Some(format) = filter.format.as_deref().filter(|s| !s.is_empty()) {
            vars.insert("format".into(), json!(format));
        }
        if let Some(status) = filter.status.as_deref().filter(|s| !s.is_empty()) {
            vars.insert("status".into(), json!(status));
        }
        let variables = Value::Object(vars);
        let data: Data = self.ask(&queries::discover(), variables, priority).await?;
        let info = data.page.page_info;
        Ok(DiscoverShows {
            shows: data
                .page
                .media
                .into_iter()
                .filter_map(Media::into_show)
                .collect(),
            current_page: info.as_ref().and_then(|p| p.current_page).unwrap_or(1),
            has_next_page: info.as_ref().and_then(|p| p.has_next_page).unwrap_or(false),
            total: info.and_then(|p| p.total).unwrap_or(0),
        })
    }

    /// One small request, for the report of whether AniList is reached. It waits its turn like
    /// any other.
    pub async fn check(&self) -> Result<(), CatalogError> {
        let asked = self.ask::<Value>(queries::CHECK, json!({}), Priority::Visible);
        asked.await.map(drop)
    }

    /// How long no request goes out, as the limiter has it.
    pub fn held_for(&self) -> Duration {
        self.limiter.held_for()
    }

    /// Sends a query, and notes whether it failed.
    async fn ask<T: DeserializeOwned>(
        &self,
        query: &str,
        variables: Value,
        priority: Priority,
    ) -> Result<T, CatalogError> {
        let answer = self.answered(query, variables, priority).await;
        match &answer {
            // Also that it has no show of an ID is an answer.
            Ok(_) | Err(CatalogError::NotFound) => {
                if self.failed.swap(false, Ordering::Relaxed) {
                    self.recovered.notify_one();
                }
            }
            Err(_) => self.failed.store(true, Ordering::Relaxed),
        }
        answer
    }

    /// The answer to a query. A request that AniList refuses as one too many goes out once
    /// more, after the wait it names.
    async fn answered<T: DeserializeOwned>(
        &self,
        query: &str,
        variables: Value,
        priority: Priority,
    ) -> Result<T, CatalogError> {
        let body = json!({ "query": query, "variables": variables });
        let mut again = true;
        loop {
            let turn = self.limiter.acquire(priority, self.deadline).await;
            turn.map_err(|held| CatalogError::RateLimited {
                seconds: held.as_secs().max(1),
            })?;
            let response = self.send(&body).await?;
            if response.status() == StatusCode::TOO_MANY_REQUESTS {
                let wait = number(&response, header::RETRY_AFTER.as_str())
                    .map_or(DEFAULT_WAIT, |seconds| Duration::from_secs(seconds.into()))
                    .min(LONGEST_WAIT);
                tracing::warn!(seconds = wait.as_secs(), "AniList asks to wait");
                self.limiter.stop_for(wait);
                if std::mem::take(&mut again) {
                    continue;
                }
                return Err(CatalogError::RateLimited {
                    seconds: wait.as_secs(),
                });
            }
            if number(&response, "x-ratelimit-remaining").is_some_and(|left| left <= FEW_LEFT) {
                self.limiter.stop_for(PAUSE_WHEN_FEW_ARE_LEFT);
            }
            return read(response).await;
        }
    }

    async fn send(&self, body: &Value) -> Result<Response, CatalogError> {
        let client = self
            .connection
            .client()
            .ok_or_else(|| CatalogError::Network("there is no connection to use".into()))?;
        let request = client
            .post(&self.endpoint)
            .map_err(network)?
            .header(header::ACCEPT, "application/json")
            .timeout(REQUEST_TIMEOUT)
            .json(body);
        let sent = request.send().await;
        // Any answer says that AniList was reached, also one that is an error.
        self.reach.send_replace(sent.is_ok());
        sent.map_err(|error| network(error.into()))
    }
}

/// The `data` of an answer, or why there is none. What is logged holds no more than AniList's
/// own words and the place where the answer was not as expected.
async fn read<T: DeserializeOwned>(response: Response) -> Result<T, CatalogError> {
    let status = response.status();
    if status.is_server_error() {
        return Err(CatalogError::Network(format!("HTTP {status}")));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| network(error.into()))?;
    let answer: Answer<T> =
        serde_json::from_slice(&bytes).map_err(|error| bad(format!("HTTP {status}, {error}")))?;
    if answer.errors.iter().any(|error| error.status == Some(404)) {
        return Err(CatalogError::NotFound);
    }
    match (answer.data, answer.errors.first()) {
        (Some(data), None) if status.is_success() => Ok(data),
        (_, Some(error)) => Err(bad(format!("HTTP {status}, {}", error.message))),
        _ => Err(bad(format!("HTTP {status} without data"))),
    }
}

fn number(response: &Response, name: &str) -> Option<u32> {
    response.headers().get(name)?.to_str().ok()?.parse().ok()
}

fn network(error: HttpError) -> CatalogError {
    CatalogError::Network(error.to_string())
}

fn bad(what: impl Into<String>) -> CatalogError {
    let what = what.into();
    tracing::warn!(detail = what, "AniList sent something unexpected");
    CatalogError::BadResponse(what)
}
