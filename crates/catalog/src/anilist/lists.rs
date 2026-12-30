// SPDX-License-Identifier: GPL-3.0-or-later

//! Named lists of shows, several of them in one request.

use std::collections::HashMap;

use moonreel_common::ids::AnilistId;
use moonreel_storage::{Airing, ShowData};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::client::{AnilistClient, bad};
use super::model::Media;
use super::queries::{self, PAGE, ROW_COUNT, TRENDING_COUNT};
use crate::CatalogError;
use moonreel_common::limiter::Priority;

/// Lists combined into one request.
pub const LISTS_AT_ONCE: usize = 6;

/// A list AniList is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListQuery {
    Trending,
    Popular,
    /// The shows of a season by AniList's name of it and the year.
    Season {
        name: &'static str,
        year: i32,
    },
    /// Fewer of them, for the season that is to come.
    Upcoming {
        name: &'static str,
        year: i32,
    },
    Genre(String),
    /// What is recommended beside a show.
    Because(AnilistId),
    /// What is recommended beside any of a few shows.
    Recommended(Vec<AnilistId>),
    /// The sequels of up to [`PAGE`] shows, in the order of those.
    Sequels(Vec<AnilistId>),
    /// Which of up to any number of shows air from one time until before another.
    Airing {
        from: i64,
        to: i64,
        ids: Vec<AnilistId>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListedShow {
    pub show: ShowData,
    /// Set in a list of airings.
    pub airing: Option<Airing>,
}

#[derive(Deserialize)]
struct Shows {
    media: Vec<Media>,
}

#[derive(Deserialize)]
struct Recommended {
    media: Vec<RecommendedOf>,
}

#[derive(Deserialize)]
struct RecommendedOf {
    recommendations: Option<Nodes>,
}

#[derive(Deserialize)]
struct Nodes {
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Node {
    rating: Option<i64>,
    media_recommendation: Option<Media>,
}

#[derive(Deserialize)]
struct Related {
    media: Vec<RelatedOf>,
}

#[derive(Deserialize)]
struct RelatedOf {
    id: AnilistId,
    relations: Option<Edges>,
}

#[derive(Deserialize)]
struct Edges {
    edges: Vec<Edge>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Edge {
    relation_type: Option<String>,
    node: Option<Media>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Schedule {
    #[serde(default)]
    page_info: MorePages,
    airing_schedules: Vec<Scheduled>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MorePages {
    has_next_page: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Scheduled {
    episode: u32,
    airing_at: i64,
    media: Option<Media>,
}

impl Schedule {
    fn shows(self) -> Vec<ListedShow> {
        let listed = self.airing_schedules.into_iter().filter_map(|scheduled| {
            Some(ListedShow {
                show: scheduled.media?.into_listed()?,
                airing: Some(Airing {
                    episode: scheduled.episode,
                    at: scheduled.airing_at,
                }),
            })
        });
        listed.collect()
    }
}

impl ListQuery {
    /// The name of the list in the request, which is also where its variables begin.
    fn alias(&self, at: usize) -> String {
        match self {
            Self::Trending => "trending".into(),
            Self::Popular => "popular".into(),
            Self::Season { .. } => "season".into(),
            Self::Upcoming { .. } => "upcoming".into(),
            Self::Genre(_) => format!("genre{at}"),
            Self::Because(_) => format!("because{at}"),
            Self::Recommended(_) => "recommended".into(),
            Self::Sequels(_) => "sequels".into(),
            Self::Airing { .. } => "airing".into(),
        }
    }

    /// The variables it declares, the list itself, and the values.
    fn part(&self, alias: &str) -> (String, String, Vec<(String, Value)>) {
        let by_season = |name: &str, year: i32, count: usize| {
            let filter = format!("season: ${alias}, seasonYear: ${alias}Year, ");
            (
                format!("${alias}: MediaSeason, ${alias}Year: Int"),
                queries::listed(alias, count, &filter, "POPULARITY_DESC"),
                vec![
                    (alias.to_owned(), json!(name)),
                    (format!("{alias}Year"), json!(year)),
                ],
            )
        };
        match self {
            Self::Trending => (
                String::new(),
                queries::listed(alias, TRENDING_COUNT, "", "TRENDING_DESC"),
                Vec::new(),
            ),
            Self::Popular => (
                String::new(),
                queries::listed(alias, ROW_COUNT, "", "POPULARITY_DESC"),
                Vec::new(),
            ),
            Self::Season { name, year } => by_season(name, *year, PAGE),
            Self::Upcoming { name, year } => by_season(name, *year, ROW_COUNT),
            Self::Genre(genre) => (
                format!("${alias}: String"),
                queries::listed(
                    alias,
                    ROW_COUNT,
                    &format!("genre: ${alias}, "),
                    "TRENDING_DESC",
                ),
                vec![(alias.to_owned(), json!(genre))],
            ),
            Self::Because(id) => (
                format!("${alias}: Int"),
                queries::recommended(alias),
                vec![(alias.to_owned(), json!(id))],
            ),
            Self::Recommended(ids) => (
                format!("${alias}: [Int]"),
                queries::recommended_beside(alias, ids.len()),
                vec![(alias.to_owned(), json!(ids))],
            ),
            Self::Sequels(ids) => (
                format!("${alias}: [Int]"),
                queries::related(alias),
                vec![(alias.to_owned(), json!(ids))],
            ),
            Self::Airing { from, to, ids } => (
                format!("${alias}: [Int], ${alias}From: Int, ${alias}To: Int"),
                queries::airing_of(alias),
                vec![
                    (alias.to_owned(), json!(ids)),
                    (format!("{alias}From"), json!(from - 1)),
                    (format!("{alias}To"), json!(to)),
                ],
            ),
        }
    }

    fn read(&self, answer: Value) -> Result<Vec<ListedShow>, CatalogError> {
        let found: Vec<Media> = match self {
            Self::Airing { .. } => return Ok(typed::<Schedule>(answer)?.shows()),
            Self::Because(_) => {
                let of = typed::<Recommended>(answer)?.media.into_iter();
                let nodes = of.filter_map(|show| Some(show.recommendations?.nodes));
                nodes
                    .flatten()
                    .filter_map(|node| node.media_recommendation)
                    .filter(Media::is_anime)
                    .collect()
            }
            Self::Recommended(_) => {
                let of = typed::<Recommended>(answer)?.media.into_iter();
                let nodes = of.filter_map(|show| Some(show.recommendations?.nodes));
                // What more of the shows have in common comes first, and then what more people
                // agree on.
                let mut found: Vec<(Media, u32, i64)> = Vec::new();
                for node in nodes.flatten() {
                    let rating = node.rating.unwrap_or(0);
                    let Some(show) = node.media_recommendation.filter(Media::is_anime) else {
                        continue;
                    };
                    match found.iter_mut().find(|(other, ..)| other.id() == show.id()) {
                        Some((_, beside, sum)) => {
                            *beside += 1;
                            *sum += rating;
                        }
                        None => found.push((show, 1, rating)),
                    }
                }
                found.sort_by_key(|(_, beside, sum)| std::cmp::Reverse((*beside, *sum)));
                found.into_iter().map(|(show, ..)| show).collect()
            }
            Self::Sequels(ids) => {
                let mut of = typed::<Related>(answer)?.media;
                of.sort_by_key(|show| ids.iter().position(|id| *id == show.id));
                let edges = of
                    .into_iter()
                    .filter_map(|show| Some(show.relations?.edges));
                edges
                    .flatten()
                    .filter(|edge| edge.relation_type.as_deref() == Some("SEQUEL"))
                    .filter_map(|edge| edge.node)
                    .filter(Media::is_anime)
                    .collect()
            }
            _ => typed::<Shows>(answer)?.media,
        };
        let mut shows: Vec<ListedShow> = Vec::with_capacity(found.len());
        for show in found.into_iter().filter_map(Media::into_listed) {
            // Two shows may have the same sequel.
            if !shows
                .iter()
                .any(|kept| kept.show.anilist_id == show.anilist_id)
            {
                shows.push(ListedShow { show, airing: None });
            }
        }
        Ok(shows)
    }
}

fn typed<T: DeserializeOwned>(answer: Value) -> Result<T, CatalogError> {
    serde_json::from_value(answer).map_err(|error| bad(error.to_string()))
}

impl AnilistClient {
    /// Up to [`LISTS_AT_ONCE`] lists in one request, in the order they were asked in.
    pub async fn lists(
        &self,
        asked: &[ListQuery],
        priority: Priority,
    ) -> Result<Vec<Vec<ListedShow>>, CatalogError> {
        let mut parts = Vec::with_capacity(asked.len());
        let mut variables = Map::new();
        for (at, list) in asked.iter().enumerate() {
            let (declared, list, values) = list.part(&list.alias(at));
            parts.push((declared, list));
            variables.extend(values);
        }
        let query = queries::combined(&parts);
        let mut data: HashMap<String, Value> = self.ask(&query, variables.into(), priority).await?;
        let lists = asked.iter().enumerate().map(|(at, list)| {
            let answer = data.remove(&list.alias(at));
            list.read(answer.ok_or_else(|| bad("a list that was asked for has no answer"))?)
        });
        lists.collect()
    }

    /// All that airs from one time until before another, by time. No more than `pages` requests
    /// are made for it.
    pub async fn schedule(
        &self,
        from: i64,
        to: i64,
        pages: u32,
        priority: Priority,
    ) -> Result<Vec<ListedShow>, CatalogError> {
        #[derive(Deserialize)]
        struct Data {
            #[serde(rename = "Page")]
            page: Schedule,
        }
        let mut found = Vec::new();
        for page in 1..=pages {
            let variables = json!({ "from": from - 1, "to": to, "page": page });
            let data: Data = self.ask(&queries::schedule(), variables, priority).await?;
            let more = data.page.page_info.has_next_page == Some(true);
            found.extend(data.page.shows());
            if !more {
                break;
            }
        }
        Ok(found)
    }
}
