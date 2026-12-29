// SPDX-License-Identifier: GPL-3.0-or-later

//! AniList's answers, and the shows Moonreel keeps of them.

use moonreel_common::ids::{AnilistId, MalId};
use moonreel_storage::{
    CharacterEntry, EpisodeTitle, Recommendation, Relation, ShowData, ShowDetailExtra, ShowTag,
    StaffEntry, TrailerInfo,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Media {
    id: u32,
    id_mal: Option<u32>,
    title: Option<Title>,
    synonyms: Option<Vec<String>>,
    format: Option<String>,
    status: Option<String>,
    episodes: Option<u32>,
    duration: Option<u32>,
    season: Option<String>,
    season_year: Option<u32>,
    average_score: Option<u32>,
    genres: Option<Vec<String>>,
    cover_image: Option<Cover>,
    next_airing_episode: Option<Airing>,
    /// Required: without it an adult entry could not be told from another.
    is_adult: bool,
    description: Option<String>,
    banner_image: Option<String>,
    start_date: Option<Date>,
    end_date: Option<Date>,
    source: Option<String>,
    popularity: Option<u32>,
    favourites: Option<u32>,
    hashtag: Option<String>,
    trailer: Option<RawTrailer>,
    studios: Option<StudioEdges>,
    tags: Option<Vec<RawTag>>,
    characters: Option<CharacterEdges>,
    staff: Option<StaffEdges>,
    recommendations: Option<RecommendationNodes>,
    streaming_episodes: Option<Vec<RawStreamingEpisode>>,
    relations: Option<Edges>,
}

#[derive(Debug, Deserialize)]
struct RawTrailer {
    id: Option<String>,
    site: Option<String>,
}

#[derive(Debug, Deserialize)]
struct StudioEdges {
    edges: Vec<StudioEdge>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StudioEdge {
    is_main: bool,
    node: Option<StudioNode>,
}

#[derive(Debug, Deserialize)]
struct StudioNode {
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTag {
    name: String,
    rank: Option<u32>,
    #[serde(default)]
    is_media_spoiler: bool,
    #[serde(default)]
    is_general_spoiler: bool,
}

#[derive(Debug, Deserialize)]
struct FullName {
    full: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Portrait {
    medium: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CharacterEdges {
    edges: Vec<CharacterEdge>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CharacterEdge {
    role: Option<String>,
    node: Option<PersonNode>,
    #[serde(default)]
    voice_actors: Vec<VoiceActorNode>,
}

#[derive(Debug, Deserialize)]
struct PersonNode {
    name: Option<FullName>,
    image: Option<Portrait>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VoiceActorNode {
    name: Option<FullName>,
    language_v2: Option<String>,
    image: Option<Portrait>,
}

#[derive(Debug, Deserialize)]
struct StaffEdges {
    edges: Vec<StaffEdge>,
}

#[derive(Debug, Deserialize)]
struct StaffEdge {
    role: Option<String>,
    node: Option<PersonNode>,
}

#[derive(Debug, Deserialize)]
struct RecommendationNodes {
    nodes: Vec<RawRecommendationNode>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRecommendationNode {
    rating: Option<i32>,
    media_recommendation: Option<RawRecommendedMedia>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRecommendedMedia {
    id: u32,
    title: Option<Title>,
    format: Option<String>,
    episodes: Option<u32>,
    average_score: Option<u32>,
    cover_image: Option<Cover>,
    #[serde(default)]
    is_adult: bool,
}

#[derive(Debug, Deserialize)]
struct RawStreamingEpisode {
    title: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Title {
    romaji: Option<String>,
    english: Option<String>,
    native: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cover {
    large: Option<String>,
    extra_large: Option<String>,
    color: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Airing {
    episode: u32,
    airing_at: i64,
}

#[derive(Debug, Deserialize)]
struct Date {
    year: Option<u32>,
    month: Option<u32>,
    day: Option<u32>,
}

impl Date {
    /// ISO, as far as it is known. A day without its month says nothing.
    fn iso(&self) -> Option<String> {
        let year = self.year?;
        Some(match (self.month, self.day) {
            (Some(month), Some(day)) => format!("{year:04}-{month:02}-{day:02}"),
            (Some(month), None) => format!("{year:04}-{month:02}"),
            (None, _) => format!("{year:04}"),
        })
    }
}

#[derive(Debug, Deserialize)]
struct Edges {
    edges: Vec<Edge>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Edge {
    relation_type: Option<String>,
    node: Option<Node>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Node {
    id: u32,
    #[serde(rename = "type")]
    kind: Option<String>,
    format: Option<String>,
    is_adult: bool,
    title: Option<Title>,
}

impl Media {
    pub(crate) fn id(&self) -> AnilistId {
        AnilistId(self.id)
    }

    /// The show, or nothing for an adult entry: those are never kept or shown.
    pub(crate) fn into_show(self) -> Option<ShowData> {
        if self.is_adult {
            return None;
        }
        let title = self.title.unwrap_or_default();
        let cover = self.cover_image.unwrap_or_default();
        let relations = self.relations.map(|relations| relations.edges);
        let mut studios = Vec::new();
        let mut producers = Vec::new();
        for edge in self.studios.map(|s| s.edges).unwrap_or_default() {
            let Some(name) = edge.node.map(|n| n.name).filter(|s| !s.is_empty()) else {
                continue;
            };
            if edge.is_main {
                if !studios.contains(&name) {
                    studios.push(name);
                }
            } else if !producers.contains(&name) {
                producers.push(name);
            }
        }
        let trailer = self.trailer.and_then(|t| {
            let id = t.id.filter(|s| !s.is_empty())?;
            let site = t.site.filter(|s| !s.is_empty())?;
            Some(TrailerInfo { id, site })
        });
        let tags = self
            .tags
            .unwrap_or_default()
            .into_iter()
            .filter(|t| !t.name.is_empty())
            .take(18)
            .map(|t| ShowTag {
                name: t.name,
                rank: t.rank,
                is_spoiler: t.is_media_spoiler || t.is_general_spoiler,
            })
            .collect();
        let characters = self
            .characters
            .map(|c| c.edges)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|edge| {
                let node = edge.node?;
                let name = node.name?.full.filter(|s| !s.is_empty())?;
                let va = edge.voice_actors.into_iter().next();
                Some(CharacterEntry {
                    name,
                    role: edge.role,
                    image_url: node.image.and_then(|i| i.medium),
                    va_name: va
                        .as_ref()
                        .and_then(|v| v.name.as_ref()?.full.clone())
                        .filter(|s| !s.is_empty()),
                    va_lang: va.as_ref().and_then(|v| v.language_v2.clone()),
                    va_image_url: va.and_then(|v| v.image?.medium),
                })
            })
            .collect();
        let staff = self
            .staff
            .map(|s| s.edges)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|edge| {
                let node = edge.node?;
                let name = node.name?.full.filter(|s| !s.is_empty())?;
                Some(StaffEntry {
                    name,
                    role: edge.role,
                    image_url: node.image.and_then(|i| i.medium),
                })
            })
            .collect();
        let recommendations = self
            .recommendations
            .map(|r| r.nodes)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|node| {
                let media = node.media_recommendation?;
                if media.is_adult {
                    return None;
                }
                let t = media.title.unwrap_or_default();
                let cover = media.cover_image.unwrap_or_default();
                Some(Recommendation {
                    anilist_id: AnilistId(media.id),
                    title_romaji: t.romaji,
                    title_english: t.english,
                    format: media.format,
                    episodes_total: media.episodes,
                    score: media.average_score,
                    cover_color: cover.color,
                    cover_url: cover.large,
                    rating: node.rating.unwrap_or(0),
                })
            })
            .collect();
        let episode_titles = self
            .streaming_episodes
            .unwrap_or_default()
            .into_iter()
            .filter_map(|ep| parse_streaming_episode(ep.title.as_deref()?))
            .collect();
        let extra = ShowDetailExtra {
            studios,
            producers,
            source: self.source,
            popularity: self.popularity,
            favourites: self.favourites,
            hashtag: self.hashtag.filter(|s| !s.is_empty()),
            trailer,
            tags,
            characters,
            staff,
            recommendations,
            episode_titles,
        };
        Some(ShowData {
            anilist_id: AnilistId(self.id),
            mal_id: self.id_mal.map(MalId),
            title_romaji: title.romaji,
            title_english: title.english,
            title_native: title.native,
            synonyms: self.synonyms.unwrap_or_default(),
            format: self.format,
            status: self.status,
            episodes_total: self.episodes,
            duration_min: self.duration,
            season: self.season,
            season_year: self.season_year,
            start_date: self.start_date.and_then(|date| date.iso()),
            end_date: self.end_date.and_then(|date| date.iso()),
            genres: self.genres.unwrap_or_default(),
            score: self.average_score,
            synopsis: self.description.as_deref().and_then(plain_text),
            cover_url: cover.large,
            cover_url_extra_large: cover.extra_large,
            cover_color: cover.color,
            banner_url: self.banner_image,
            next_airing_episode: self.next_airing_episode.as_ref().map(|next| next.episode),
            next_airing_at: self.next_airing_episode.map(|next| next.airing_at),
            relations: relations
                .unwrap_or_default()
                .into_iter()
                .filter_map(relation)
                .collect(),
            extra,
        })
    }
}

/// Parses AniList's `streamingEpisodes.title` (e.g. `"Episode 1 - The Beginning"`).
fn parse_streaming_episode(raw: &str) -> Option<EpisodeTitle> {
    let trimmed = raw.trim();
    let rest = trimmed
        .strip_prefix("Episode ")
        .or_else(|| trimmed.strip_prefix("Ep. "))
        .or_else(|| trimmed.strip_prefix("Ep "))?;
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(rest.len());
    let num = rest[..end].trim_end_matches('.');
    if num.is_empty() {
        return None;
    }
    let after = rest[end..].trim_start();
    let title = after
        .strip_prefix('-')
        .or_else(|| after.strip_prefix('–'))
        .or_else(|| after.strip_prefix('—'))
        .or_else(|| after.strip_prefix(':'))
        .unwrap_or(after)
        .trim();
    if title.is_empty() {
        return None;
    }
    Some(EpisodeTitle {
        episode: num.to_string(),
        title: title.to_string(),
    })
}

/// A related anime. Books have no page to lead to, and adult entries are not shown.
fn relation(edge: Edge) -> Option<Relation> {
    let node = edge.node?;
    if node.is_adult || node.kind.as_deref() != Some("ANIME") {
        return None;
    }
    let title = node.title.unwrap_or_default();
    Some(Relation {
        anilist_id: AnilistId(node.id),
        relation: edge.relation_type?,
        title_romaji: title.romaji,
        title_english: title.english,
        format: node.format,
    })
}

/// A description as plain text: line breaks for `<br>`, no other markup, entities resolved.
/// None when nothing is left.
fn plain_text(html: &str) -> Option<String> {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        let tag = &rest[start..];
        // `<` before a letter, `/` or `!` starts a tag. Any other is just the sign.
        let is_tag =
            tag[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!');
        match tag.find('>').filter(|_| is_tag) {
            Some(end) => {
                let name = tag[1..end].trim_start_matches('/');
                let name = name.split(|c: char| !c.is_ascii_alphabetic()).next();
                rest = &tag[end + 1..];
                if name.is_some_and(|name| name.eq_ignore_ascii_case("br")) {
                    text.push('\n');
                    // AniList writes the break itself after the tag, which is the same one.
                    let after = rest.trim_start_matches([' ', '\r']);
                    rest = after.strip_prefix('\n').unwrap_or(after);
                }
            }
            None => {
                text.push('<');
                rest = &tag[1..];
            }
        }
    }
    text.push_str(rest);

    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim) {
        // One empty line between paragraphs, none at the start.
        if !line.is_empty() || lines.last().is_some_and(|last| !last.is_empty()) {
            lines.push(line);
        }
    }
    let joined = entities(lines.join("\n").trim_end());
    (!joined.is_empty()).then_some(joined)
}

/// Resolved after the tags are gone, so that `&lt;b&gt;` stays the text `<b>`.
fn entities(text: &str) -> String {
    const NAMED: [(&str, char); 10] = [
        ("amp", '&'),
        ("lt", '<'),
        ("gt", '>'),
        ("quot", '"'),
        ("apos", '\''),
        ("nbsp", ' '),
        ("mdash", '—'),
        ("ndash", '–'),
        ("hellip", '…'),
        ("rsquo", '’'),
    ];
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let decoded = rest[1..]
            .split_once(';')
            // No name is longer, and `&` alone is an ordinary character.
            .filter(|(name, _)| name.len() <= 8)
            .and_then(|(name, _)| {
                let decoded = match name.strip_prefix('#') {
                    Some(number) => {
                        let code = match number.strip_prefix(['x', 'X']) {
                            Some(hex) => u32::from_str_radix(hex, 16),
                            None => number.parse(),
                        };
                        code.ok().and_then(char::from_u32)
                    }
                    None => NAMED
                        .iter()
                        .find(|(known, _)| *known == name)
                        .map(|(_, c)| *c),
                };
                decoded.map(|decoded| (decoded, name.len() + 2))
            });
        match decoded {
            Some((character, length)) => {
                out.push(character);
                rest = &rest[length..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
#[path = "model_test.rs"]
mod model_test;
