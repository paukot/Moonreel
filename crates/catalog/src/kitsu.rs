// SPDX-License-Identifier: GPL-3.0-or-later

//! Fetches per-episode titles, synopses, and air dates from Kitsu's public JSON:API
//! (`https://kitsu.app/api/edge`, already on the network allow-list).

use std::time::Duration;

use moonreel_common::http::{Connection, header};
use moonreel_common::ids::AnilistId;
use moonreel_storage::EpisodeMetadata;
use serde::Deserialize;

/// Where Kitsu answers.
pub const ENDPOINT: &str = "https://kitsu.app/api/edge";
const TIMEOUT: Duration = Duration::from_secs(12);
const PAGE_LIMIT: usize = 20;
const MAX_PAGES: usize = 5;

#[derive(Deserialize)]
struct MappingResponse {
    #[serde(default)]
    data: Vec<MappingItem>,
}

#[derive(Deserialize)]
struct MappingItem {
    relationships: Option<MappingRelationships>,
}

#[derive(Deserialize)]
struct MappingRelationships {
    item: Option<RelationData>,
}

#[derive(Deserialize)]
struct RelationData {
    data: Option<ResourceRef>,
}

#[derive(Deserialize)]
struct ResourceRef {
    id: String,
}

#[derive(Deserialize)]
struct EpisodesResponse {
    #[serde(default)]
    data: Vec<EpisodeItem>,
    links: Option<PageLinks>,
}

#[derive(Deserialize)]
struct PageLinks {
    next: Option<String>,
}

#[derive(Deserialize)]
struct EpisodeItem {
    attributes: EpisodeAttributes,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EpisodeAttributes {
    number: Option<u32>,
    canonical_title: Option<String>,
    synopsis: Option<String>,
    description: Option<String>,
    airdate: Option<String>,
}

/// Fetches up to 100 episode entries (title, synopsis, air date) for an AniList show via Kitsu.
pub(crate) async fn fetch_episodes(
    connection: &Connection,
    endpoint: &str,
    anilist_id: AnilistId,
) -> Option<Vec<EpisodeMetadata>> {
    let client = connection.client()?;
    let mapping_url = format!(
        "{endpoint}/mappings?filter[externalSite]=anilist/anime&filter[externalId]={}&include=item",
        anilist_id.0
    );
    let resp = client
        .get(&mapping_url)
        .ok()?
        .header(header::ACCEPT, "application/vnd.api+json")
        .timeout(TIMEOUT)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let mapping: MappingResponse = resp.json().await.ok()?;
    let kitsu_id = mapping
        .data
        .into_iter()
        .find_map(|item| item.relationships?.item?.data.map(|r| r.id))?;
    if !kitsu_id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    let mut episodes = Vec::new();
    for page in 0..MAX_PAGES {
        let offset = page * PAGE_LIMIT;
        let url = format!(
            "{endpoint}/anime/{kitsu_id}/episodes?sort=number&page[limit]={PAGE_LIMIT}&page[offset]={offset}"
        );
        let resp = client
            .get(&url)
            .ok()?
            .header(header::ACCEPT, "application/vnd.api+json")
            .timeout(TIMEOUT)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            // A part of the list would stand for all of it until it is old.
            return None;
        }
        let body: EpisodesResponse = resp.json().await.ok()?;
        for item in body.data {
            let Some(number) = item.attributes.number else {
                continue;
            };
            let title = item
                .attributes
                .canonical_title
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let synopsis = item
                .attributes
                .synopsis
                .or(item.attributes.description)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let airdate = item
                .attributes
                .airdate
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            if title.is_none() && synopsis.is_none() && airdate.is_none() {
                continue;
            }
            episodes.push(EpisodeMetadata {
                episode: number.to_string(),
                title,
                synopsis,
                airdate,
            });
        }
        if body.links.and_then(|l| l.next).is_none() {
            break;
        }
    }

    Some(episodes)
}
