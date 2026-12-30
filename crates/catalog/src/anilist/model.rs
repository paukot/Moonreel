// SPDX-License-Identifier: GPL-3.0-or-later

//! AniList's answers, and the shows Moonreel keeps of them.

use moonreel_common::ids::{AnilistId, MalId};
use moonreel_storage::{
    CharacterEntry, EpisodeTitle, ExternalLink, Ranking, Recommendation, Relation, ReviewEntry,
    ScoreCount, ShowData, ShowDetailExtra, ShowTag, StaffEntry, StatusCount, StudioEntry,
    TrailerInfo,
};
use serde::Deserialize;

use super::discover::DiscoverQuery;

/// How much of a description a list keeps.
const SYNOPSIS_START: usize = 300;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Media {
    id: u32,
    /// `ANIME` or `MANGA`. Asked for only where both can come.
    #[serde(rename = "type")]
    kind: Option<String>,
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
    country_of_origin: Option<String>,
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
    rankings: Option<Vec<RawRanking>>,
    stats: Option<Stats>,
    external_links: Option<Vec<RawLink>>,
    reviews: Option<ReviewNodes>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawRanking {
    rank: u32,
    #[serde(rename = "type")]
    kind: String,
    format: Option<String>,
    year: Option<u32>,
    season: Option<String>,
    all_time: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    score_distribution: Option<Vec<ScoreCount>>,
    status_distribution: Option<Vec<StatusCount>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLink {
    site: String,
    url: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    language: Option<String>,
    is_disabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct ReviewNodes {
    nodes: Vec<RawReview>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawReview {
    id: u32,
    summary: Option<String>,
    score: Option<u32>,
    rating: Option<u32>,
    rating_amount: Option<u32>,
    private: Option<bool>,
    user: Option<Author>,
}

#[derive(Debug, Deserialize)]
struct Author {
    name: String,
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
    id: u32,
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
pub(crate) struct CharacterEdges {
    pub(crate) edges: Vec<CharacterEdge>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CharacterEdge {
    pub(crate) role: Option<String>,
    pub(crate) node: Option<PersonNode>,
    #[serde(default)]
    pub(crate) voice_actors: Vec<VoiceActorNode>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PersonNode {
    pub(crate) id: u32,
    name: Option<FullName>,
    image: Option<Portrait>,
}

impl PersonNode {
    /// Its number, name and picture. None without a name to show.
    pub(crate) fn named(self) -> Option<(u32, String, Option<String>)> {
        let name = self.name?.full.filter(|name| !name.is_empty())?;
        Some((self.id, name, self.image.and_then(|image| image.medium)))
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VoiceActorNode {
    pub(crate) language_v2: Option<String>,
    #[serde(flatten)]
    pub(crate) person: PersonNode,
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
    cover_image: Option<Cover>,
}

impl Media {
    pub(crate) fn id(&self) -> AnilistId {
        AnilistId(self.id)
    }

    pub(crate) fn is_anime(&self) -> bool {
        self.kind.as_deref() == Some("ANIME")
    }

    /// Whether a filter lets it through that AniList cannot apply itself: a studio's shows
    /// take none.
    pub(crate) fn fits(&self, filter: &DiscoverQuery) -> bool {
        fn within<T: PartialOrd>(value: Option<T>, from: Option<T>, to: Option<T>) -> bool {
            match value {
                Some(value) => {
                    from.is_none_or(|from| value >= from) && to.is_none_or(|to| value <= to)
                }
                None => from.is_none() && to.is_none(),
            }
        }
        fn one_of(value: Option<&String>, wanted: &[String]) -> bool {
            wanted.is_empty() || value.is_some_and(|value| wanted.contains(value))
        }
        fn same(value: Option<&String>, wanted: Option<&str>) -> bool {
            wanted.is_none_or(|wanted| value.is_some_and(|value| value == wanted))
        }
        let genres = self.genres.as_deref().unwrap_or_default();
        let has_tag = |name: &String| self.tags.iter().flatten().any(|tag| tag.name == *name);
        let titles = self.title.iter().flat_map(|title| {
            let own = [&title.romaji, &title.english, &title.native];
            own.into_iter().flatten()
        });
        let mut titles = titles.chain(self.synonyms.iter().flatten());
        let year = self.start_date.as_ref().and_then(|date| date.year);
        filter.search().is_none_or(|search| {
            let search = search.to_lowercase();
            titles.any(|title| title.to_lowercase().contains(&search))
        }) && filter.genres.iter().all(|genre| genres.contains(genre))
            && filter.tags.iter().all(has_tag)
            && !filter.without_tags.iter().any(has_tag)
            && same(self.season.as_ref(), filter.season.as_deref())
            && within(self.season_year, filter.year, filter.year)
            && within(year, filter.year_from, filter.year_to)
            && one_of(self.format.as_ref(), &filter.formats)
            && one_of(self.status.as_ref(), &filter.statuses)
            && one_of(self.source.as_ref(), &filter.sources)
            && same(self.country_of_origin.as_ref(), filter.country.as_deref())
            && within(self.average_score, filter.score_from, filter.score_to)
            && within(self.episodes, filter.episodes_from, filter.episodes_to)
            && within(self.duration, filter.minutes_from, filter.minutes_to)
    }

    /// The show as a list keeps it: with the start of its description only.
    pub(crate) fn into_listed(self) -> Option<ShowData> {
        let mut show = self.into_show()?;
        show.synopsis = show.synopsis.map(|text| start_of(text, SYNOPSIS_START));
        // A filter may have asked for more than a list carries.
        show.extra = ShowDetailExtra {
            studios: show.extra.studios,
            trailer: show.extra.trailer,
            ..ShowDetailExtra::default()
        };
        Some(show)
    }

    /// The show, or nothing for an adult entry: those are never kept or shown.
    pub(crate) fn into_show(self) -> Option<ShowData> {
        if self.is_adult {
            return None;
        }
        let title = self.title.unwrap_or_default();
        let cover = self.cover_image.unwrap_or_default();
        let relations = self.relations.map(|relations| relations.edges);
        let mut studios: Vec<StudioEntry> = Vec::new();
        let mut producers: Vec<StudioEntry> = Vec::new();
        for edge in self.studios.map(|s| s.edges).unwrap_or_default() {
            let Some(node) = edge.node.filter(|node| !node.name.is_empty()) else {
                continue;
            };
            let list = if edge.is_main {
                &mut studios
            } else {
                &mut producers
            };
            if !list.iter().any(|studio| studio.name == node.name) {
                list.push(StudioEntry {
                    id: Some(node.id),
                    name: node.name,
                });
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
                let (id, name, image_url) = edge.node?.named()?;
                let va = edge.voice_actors.into_iter().next();
                let va_lang = va.as_ref().and_then(|va| va.language_v2.clone());
                let va = va.and_then(|va| va.person.named());
                let (va_id, va_name, va_image_url) = match va {
                    Some((id, name, image)) => (Some(id), Some(name), image),
                    None => (None, None, None),
                };
                Some(CharacterEntry {
                    id: Some(id),
                    name,
                    role: edge.role,
                    image_url,
                    va_id,
                    va_name,
                    va_lang,
                    va_image_url,
                })
            })
            .collect();
        let staff = self
            .staff
            .map(|s| s.edges)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|edge| {
                let (id, name, image_url) = edge.node?.named()?;
                Some(StaffEntry {
                    id: Some(id),
                    name,
                    role: edge.role,
                    image_url,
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
        let rankings = self.rankings.unwrap_or_default().into_iter();
        let stats = self.stats.unwrap_or_default();
        let links = self.external_links.unwrap_or_default().into_iter();
        let reviews = self.reviews.map(|reviews| reviews.nodes);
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
            rankings: rankings
                .map(|ranking| Ranking {
                    rank: ranking.rank,
                    kind: ranking.kind,
                    format: ranking.format,
                    year: ranking.year,
                    season: ranking.season,
                    all_time: ranking.all_time.unwrap_or(false),
                })
                .collect(),
            score_distribution: stats.score_distribution.unwrap_or_default(),
            status_distribution: stats.status_distribution.unwrap_or_default(),
            external_links: links.filter_map(link).collect(),
            reviews: reviews
                .unwrap_or_default()
                .into_iter()
                .filter_map(review)
                .collect(),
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

/// A link that leads somewhere: AniList keeps those of pages that are gone.
fn link(link: RawLink) -> Option<ExternalLink> {
    let url = link.url.filter(|url| {
        // The page hands it to the user's browser.
        url.starts_with("https://") || url.starts_with("http://")
    })?;
    (link.is_disabled != Some(true)).then_some(ExternalLink {
        site: link.site,
        url,
        kind: link.kind,
        language: link.language,
    })
}

fn review(review: RawReview) -> Option<ReviewEntry> {
    if review.private == Some(true) {
        return None;
    }
    Some(ReviewEntry {
        id: review.id,
        summary: review.summary.filter(|summary| !summary.is_empty())?,
        score: review.score,
        rating: review.rating.unwrap_or(0),
        votes: review.rating_amount.unwrap_or(0),
        author: review.user?.name,
    })
}

/// A related anime. Books have no page to lead to, and adult entries are not shown.
fn relation(edge: Edge) -> Option<Relation> {
    let node = edge.node?;
    if node.is_adult || node.kind.as_deref() != Some("ANIME") {
        return None;
    }
    let title = node.title.unwrap_or_default();
    let cover = node.cover_image.unwrap_or_default();
    Some(Relation {
        anilist_id: AnilistId(node.id),
        relation: edge.relation_type?,
        title_romaji: title.romaji,
        title_english: title.english,
        format: node.format,
        cover_url: cover.large,
        cover_color: cover.color,
    })
}

/// Up to `most` characters of a text, cut between two words.
fn start_of(text: String, most: usize) -> String {
    let Some((end, _)) = text.char_indices().nth(most) else {
        return text;
    };
    let start = &text[..end];
    // A text without spaces, such as a Japanese one, is cut where it is.
    let words = start.rsplit_once(char::is_whitespace);
    let start = words.map_or(start, |(words, _)| words);
    let start = start.trim_end_matches(|c: char| c.is_whitespace() || c == ',');
    format!("{start}…")
}

/// AniList's own markup of a person's description as plain text: what it marks as a spoiler is
/// left out, of a link the words stay.
pub(crate) fn description(text: &str) -> Option<String> {
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, spoiler)) = rest.split_once("~!") {
        shown.push_str(before);
        // One that is not closed hides all that follows.
        rest = spoiler.split_once("!~").map_or("", |(_, after)| after);
    }
    shown.push_str(rest);

    let mut plain = String::with_capacity(shown.len());
    let mut rest = shown.as_str();
    while let Some(start) = rest.find('[') {
        plain.push_str(&rest[..start]);
        let link = rest[start + 1..]
            .split_once("](")
            .and_then(|(words, after)| {
                let (_, after) = after.split_once(')')?;
                (!words.contains(['[', '\n'])).then_some((words, after))
            });
        match link {
            Some((words, after)) => {
                plain.push_str(words);
                rest = after;
            }
            None => {
                plain.push('[');
                rest = &rest[start + 1..];
            }
        }
    }
    plain.push_str(rest);
    plain_text(&plain.replace("__", "").replace("**", ""))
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
