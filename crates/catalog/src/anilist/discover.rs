// SPDX-License-Identifier: GPL-3.0-or-later

//! The filtered catalog, and what it can be filtered by.

use moonreel_common::ids::AnilistId;
use moonreel_storage::ShowData;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use ts_rs::TS;

use super::client::AnilistClient;
use super::model::Media;
use super::queries;
use crate::CatalogError;
use moonreel_common::limiter::Priority;

/// Shows on one page of the filtered catalog.
const PER_PAGE: u32 = 50;
/// AniList lists this genre beside the others. Shows of it are flagged as adult.
const ADULT_GENRE: &str = "Hentai";

/// What the filtered catalog is asked for. A filter that is left out filters nothing, and each
/// range includes both its ends.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export, optional_fields = nullable)]
pub struct DiscoverQuery {
    pub search: Option<String>,
    /// A show has all of them.
    #[ts(as = "Option<Vec<String>>", optional)]
    pub genres: Vec<String>,
    #[ts(as = "Option<Vec<String>>", optional)]
    pub tags: Vec<String>,
    #[ts(as = "Option<Vec<String>>", optional)]
    pub without_tags: Vec<String>,
    /// AniList's name of a season, such as `WINTER`.
    pub season: Option<String>,
    /// The year of the season.
    pub year: Option<u32>,
    /// The years in which a show began.
    pub year_from: Option<u32>,
    pub year_to: Option<u32>,
    #[ts(as = "Option<Vec<String>>", optional)]
    pub formats: Vec<String>,
    #[ts(as = "Option<Vec<String>>", optional)]
    pub statuses: Vec<String>,
    /// AniList's names of what shows are made from, such as `MANGA`.
    #[ts(as = "Option<Vec<String>>", optional)]
    pub sources: Vec<String>,
    /// Two letters, such as `JP`.
    pub country: Option<String>,
    pub score_from: Option<u32>,
    pub score_to: Option<u32>,
    pub episodes_from: Option<u32>,
    pub episodes_to: Option<u32>,
    pub minutes_from: Option<u32>,
    pub minutes_to: Option<u32>,
    /// AniList's number of a studio. A page may then hold fewer shows than others, since the
    /// remaining filters are applied to the pages of the studio's shows.
    pub studio: Option<u32>,
    /// Only shows with a file on this computer.
    #[ts(as = "Option<bool>", optional)]
    pub on_disk: bool,
    /// Only shows on one of the user's lists, or only those on none.
    pub in_list: Option<bool>,
    /// `trending`, `popularity`, `score`, `newest` or `title`.
    pub sort: Option<String>,
    pub page: Option<u32>,
}

impl DiscoverQuery {
    pub(crate) fn search(&self) -> Option<&str> {
        let search = self.search.as_deref().map(str::trim);
        search.filter(|search| !search.is_empty())
    }

    /// Unless another order is chosen, what fits a search best comes first.
    fn order(&self) -> &'static str {
        match self.sort.as_deref() {
            Some("popularity") => "POPULARITY_DESC",
            Some("score") => "SCORE_DESC",
            Some("newest") => "START_DATE_DESC",
            Some("title") => "TITLE_ENGLISH",
            _ if self.search().is_some() && self.studio.is_none() => "SEARCH_MATCH",
            _ => "TRENDING_DESC",
        }
    }

    /// AniList's argument for each filter that is set, with its type and value. AniList's own
    /// bounds are left out of a range, so each of them is one further out.
    fn arguments(&self, only: &ShowSet) -> Vec<(&'static str, &'static str, Value)> {
        let list = |values: &[String]| (!values.is_empty()).then(|| json!(values));
        let text = |value: &Option<String>| value.as_ref().map(|value| json!(value));
        let above = |from: Option<u32>| from.filter(|from| *from > 0).map(|from| json!(from - 1));
        let below = |to: Option<u32>| to.map(|to| json!(to.saturating_add(1)));
        // AniList writes a date as one number: 2026-04-03 is 20260403.
        let (after, before) = (
            self.year_from
                .map(|year| json!(date(year).saturating_sub(1))),
            self.year_to.map(|year| json!(date(year.saturating_add(1)))),
        );
        let (id_in, id_not_in) = match only {
            ShowSet::All => (None, None),
            ShowSet::These(ids) => (Some(json!(ids)), None),
            ShowSet::Without(ids) => (None, Some(json!(ids))),
        };
        let all = [
            ("search", "String", self.search().map(|text| json!(text))),
            ("genre_in", "[String]", list(&self.genres)),
            ("tag_in", "[String]", list(&self.tags)),
            ("tag_not_in", "[String]", list(&self.without_tags)),
            ("season", "MediaSeason", text(&self.season)),
            ("seasonYear", "Int", self.year.map(|year| json!(year))),
            ("startDate_greater", "FuzzyDateInt", after),
            ("startDate_lesser", "FuzzyDateInt", before),
            ("format_in", "[MediaFormat]", list(&self.formats)),
            ("status_in", "[MediaStatus]", list(&self.statuses)),
            ("source_in", "[MediaSource]", list(&self.sources)),
            ("countryOfOrigin", "CountryCode", text(&self.country)),
            ("averageScore_greater", "Int", above(self.score_from)),
            ("averageScore_lesser", "Int", below(self.score_to)),
            ("episodes_greater", "Int", above(self.episodes_from)),
            ("episodes_lesser", "Int", below(self.episodes_to)),
            ("duration_greater", "Int", above(self.minutes_from)),
            ("duration_lesser", "Int", below(self.minutes_to)),
            ("id_in", "[Int]", id_in),
            ("id_not_in", "[Int]", id_not_in),
        ];
        let set = all.into_iter();
        set.filter_map(|(name, kind, value)| Some((name, kind, value?)))
            .collect()
    }
}

/// The start of a year, before any date in it.
fn date(year: u32) -> u32 {
    year.saturating_mul(10_000)
}

/// Which shows count, by what is on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum ShowSet {
    All,
    These(Vec<AnilistId>),
    Without(Vec<AnilistId>),
}

#[derive(Debug)]
pub struct DiscoverShows {
    pub shows: Vec<ShowData>,
    pub current_page: u32,
    pub has_next_page: bool,
    /// As AniList counts it, which is an estimate. With a studio, all shows of that.
    pub total: u32,
}

/// What the filtered catalog can be filtered by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Filters {
    pub genres: Vec<String>,
    pub tags: Vec<TagFilter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TagFilter {
    pub name: String,
    /// AniList's group of it, such as `Theme-Action`.
    pub category: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PageInfo {
    current_page: Option<u32>,
    pub(super) has_next_page: Option<bool>,
    total: Option<u32>,
}

impl PageInfo {
    fn with(self, shows: Vec<ShowData>) -> DiscoverShows {
        DiscoverShows {
            shows,
            current_page: self.current_page.unwrap_or(1),
            has_next_page: self.has_next_page.unwrap_or(false),
            total: self.total.unwrap_or(0),
        }
    }
}

impl AnilistClient {
    /// One page of the catalog as `filter` wants it, of the shows in `only`.
    pub async fn discover(
        &self,
        filter: &DiscoverQuery,
        only: &ShowSet,
        priority: Priority,
    ) -> Result<DiscoverShows, CatalogError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Page {
            page_info: Option<PageInfo>,
            media: Vec<Media>,
        }
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Page")]
            page: Page,
        }
        let page = filter.page.unwrap_or(1);
        if let Some(studio) = filter.studio {
            let found = self
                .studio_media(studio, page, filter.order(), true, priority)
                .await?;
            let kept = found.media.into_iter().filter(|media| {
                media.fits(filter)
                    && match only {
                        ShowSet::All => true,
                        ShowSet::These(ids) => ids.contains(&media.id()),
                        ShowSet::Without(ids) => !ids.contains(&media.id()),
                    }
            });
            let shows = kept.filter_map(Media::into_listed).collect();
            return Ok(found.page_info.with(shows));
        }
        let mut variables = Map::new();
        variables.insert("page".into(), json!(page));
        variables.insert("perPage".into(), json!(PER_PAGE));
        variables.insert("sort".into(), json!([filter.order()]));
        let mut names = Vec::new();
        for (name, kind, value) in filter.arguments(only) {
            names.push((name, kind));
            variables.insert(name.into(), value);
        }
        let data: Data = self
            .ask(&queries::discover(&names), variables.into(), priority)
            .await?;
        let shows = data.page.media.into_iter();
        let shows = shows.filter_map(Media::into_listed).collect();
        Ok(data.page.page_info.unwrap_or_default().with(shows))
    }

    /// The genres and tags there are, without those for adults.
    pub async fn filters(&self, priority: Priority) -> Result<Filters, CatalogError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Tag {
            is_adult: Option<bool>,
            #[serde(flatten)]
            tag: TagFilter,
        }
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "GenreCollection")]
            genres: Vec<String>,
            #[serde(rename = "MediaTagCollection")]
            tags: Vec<Tag>,
        }
        let data: Data = self.ask(queries::FILTERS, json!({}), priority).await?;
        let genres = data.genres.into_iter();
        let tags = data.tags.into_iter();
        Ok(Filters {
            genres: genres.filter(|genre| genre != ADULT_GENRE).collect(),
            tags: tags
                .filter(|tag| tag.is_adult != Some(true))
                .map(|tag| tag.tag)
                .collect(),
        })
    }
}
