// SPDX-License-Identifier: GPL-3.0-or-later

//! AniList's answers, and the shows Moonreel keeps of them.

use moonreel_common::ids::{AnilistId, MalId};
use moonreel_storage::{Relation, ShowData};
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
    relations: Option<Edges>,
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
        })
    }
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
