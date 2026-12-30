// SPDX-License-Identifier: GPL-3.0-or-later

//! Franchise- and relation-aware AniList matcher for local anime groups
//! (docs/04-local-library.md).

use async_trait::async_trait;
use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::{Database, GroupKind, LocalGroup, MatchStatus};
use strsim::normalized_damerau_levenshtein;

use crate::error::LibraryError;
use crate::title::{Fit, Title, normalize_title};

const HIGH_CONFIDENCE: f64 = 0.85;
const REVIEW_CONFIDENCE: f64 = 0.65;
const BATCH_SIZE: usize = 10;
/// AniList gets new shows and titles, but not from one change in a folder to the next.
const ASK_AGAIN_AFTER: i64 = 24 * 3600;
/// How far sequels are followed: two shows may name each other.
pub(crate) const MOST_SEQUELS: usize = 30;

/// Minimal metadata candidate returned by `MetadataLookup` (implemented over `crates/catalog`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateShow {
    pub anilist_id: AnilistId,
    pub title_romaji: Option<String>,
    pub title_english: Option<String>,
    pub title_native: Option<String>,
    pub synonyms: Vec<String>,
    pub format: Option<String>,
    /// AniList's word, such as `FINISHED` or `NOT_YET_RELEASED`.
    pub status: Option<String>,
    pub season_year: Option<u32>,
}

impl CandidateShow {
    fn titles(&self) -> impl Iterator<Item = &String> {
        self.title_english
            .iter()
            .chain(&self.title_romaji)
            .chain(&self.title_native)
            .chain(&self.synonyms)
    }
}

/// Minimal relation edge used to resolve `Season 2`, `Part 2`, `Movie N`, or `OVA`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedShow {
    pub anilist_id: AnilistId,
    pub relation: String,
    pub format: Option<String>,
    pub title_romaji: Option<String>,
    pub title_english: Option<String>,
}

impl RelatedShow {
    /// A sequel with episodes, and no film or special.
    pub(crate) fn is_next_season(&self) -> bool {
        self.relation == "SEQUEL"
            && matches!(
                self.format.as_deref(),
                Some("TV" | "ONA" | "TV_SHORT") | None
            )
    }

    fn continues_a_season(&self) -> bool {
        self.title_romaji
            .iter()
            .chain(&self.title_english)
            .any(|title| Title::parse(title).continues_a_season())
    }
}

/// How many episodes a show has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpisodeCount {
    Known(u32),
    /// It is still airing, and nobody has said how long.
    Open,
    /// It has not aired, or AniList does not say.
    Unknown,
}

#[async_trait]
pub trait MetadataLookup: Send + Sync {
    /// Batch-searches up to 10 titles at once (mirrors AniList's `by_titles` query).
    async fn search_titles(
        &self,
        titles: &[String],
    ) -> Result<Vec<Vec<CandidateShow>>, LibraryError>;

    /// Fetches relation edges for a matched AniList show (to follow `SEQUEL` / `SIDE_STORY`).
    async fn relations(&self, id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError>;

    async fn episodes(&self, id: AnilistId) -> Result<EpisodeCount, LibraryError>;
}

/// Whether AniList is asked what a group is.
fn is_to_ask(group: &LocalGroup, now: i64) -> bool {
    let answered = group
        .asked_at
        .is_some_and(|asked| (0..ASK_AGAIN_AFTER).contains(&(now - asked)));
    !group.manual && group.match_status != MatchStatus::Matched && !answered
}

/// Matches all unlinked, non-manual groups in `groups` against AniList and persists results.
pub async fn match_groups(
    database: &Database,
    lookup: &dyn MetadataLookup,
    groups: &[LocalGroup],
) -> Result<(u32, u32), LibraryError> {
    let now = unix_now();
    let to_match: Vec<&LocalGroup> = groups.iter().filter(|g| is_to_ask(g, now)).collect();

    let mut matched_count = 0u32;
    let mut unmatched_count = 0u32;

    for chunk in to_match.chunks(BATCH_SIZE) {
        let batches = find_candidates(lookup, chunk).await?;

        for (group, candidates) in chunk.iter().zip(batches) {
            let best = pick_best_candidate(group, &candidates);
            let mut answered = true;
            if let Some(best) = best {
                let score = best.score;
                let season_id = match follow_seasons(lookup, group, best).await {
                    Ok(id) => id,
                    Err(error) => {
                        tracing::warn!(group = group.id, %error, "the sequels of a show could not be read");
                        answered = false;
                        None
                    }
                };
                let chosen_id = season_id.unwrap_or(best.id);
                // A season that was not found is no sure match.
                let status = if score >= HIGH_CONFIDENCE && season_id.is_some() {
                    matched_count += 1;
                    MatchStatus::Matched
                } else if score >= REVIEW_CONFIDENCE {
                    matched_count += 1;
                    MatchStatus::NeedsReview
                } else {
                    unmatched_count += 1;
                    MatchStatus::Unmatched
                };
                let link_id = if status == MatchStatus::Unmatched {
                    None
                } else {
                    Some(chosen_id)
                };
                database
                    .set_group_match(group.id, link_id, status, Some(score), false, now)
                    .await?;
            } else {
                unmatched_count += 1;
                database
                    .set_group_match(group.id, None, MatchStatus::Unmatched, None, false, now)
                    .await?;
            }
            if answered {
                database.set_group_asked(group.id, now).await?;
            }
        }
    }

    Ok((matched_count, unmatched_count))
}

/// What AniList finds for each group. A season or part that nothing close is found for is
/// asked for once more by its plain title: AniList may call "Part 2" "2nd Season", and then
/// the way to it is from the first season.
async fn find_candidates(
    lookup: &dyn MetadataLookup,
    groups: &[&LocalGroup],
) -> Result<Vec<Vec<CandidateShow>>, LibraryError> {
    let queries: Vec<String> = groups.iter().map(|g| build_query(g)).collect();
    let mut batches = lookup.search_titles(&queries).await?;

    let (places, titles): (Vec<usize>, Vec<String>) = groups
        .iter()
        .enumerate()
        .zip(&queries)
        .zip(&batches)
        .filter(|(((_, group), query), found)| {
            **query != group.parsed_title
                && pick_best_candidate(group, found)
                    .is_none_or(|best| best.score < REVIEW_CONFIDENCE)
        })
        .map(|(((place, group), _), _)| (place, group.parsed_title.clone()))
        .unzip();
    if !titles.is_empty() {
        let found = lookup.search_titles(&titles).await?;
        for (place, candidates) in places.into_iter().zip(found) {
            batches[place].extend(candidates);
        }
    }
    Ok(batches)
}

/// What a group is looked for as.
fn wanted(group: &LocalGroup) -> Title {
    let mut title = Title::parse(&group.parsed_title);
    // `Edgerunners 2 S01` is the first season of what is called so.
    if title.number.is_none() || group.parsed_season != Some(1) {
        title.season = group.parsed_season.or(title.season);
    }
    title.part = group.parsed_part.or(title.part);
    title
}

/// The title that AniList is asked for: it searches by words, so the folder's own are kept.
fn build_query(group: &LocalGroup) -> String {
    let mut query = group.parsed_title.clone();
    if let Some(season) = group.parsed_season.filter(|season| *season > 1) {
        query.push_str(&format!(" Season {season}"));
    }
    if let Some(part) = group.parsed_part.filter(|part| *part > 1) {
        query.push_str(&format!(" Part {part}"));
    }
    if group.inferred_kind == GroupKind::Ova && !names_ova(&group.parsed_title) {
        query.push_str(" OVA");
    }
    query
}

fn names_ova(title: &str) -> bool {
    normalize_title(title)
        .split(' ')
        .any(|word| matches!(word, "ova" | "ovas" | "oad" | "oads"))
}

/// The candidate that fits a group best.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Best {
    id: AnilistId,
    score: f64,
    /// Whether one of its titles names the season and part that the group does.
    numbered: bool,
}

fn pick_best_candidate(group: &LocalGroup, candidates: &[CandidateShow]) -> Option<Best> {
    let wanted = wanted(group);
    if wanted.name.is_empty() {
        return None;
    }
    let mut best: Option<Best> = None;
    for candidate in candidates {
        let scored = score_candidate(group, &wanted, candidate);
        if best.is_none_or(|best| scored.score > best.score) {
            best = Some(scored);
        }
    }
    best
}

fn score_candidate(group: &LocalGroup, wanted: &Title, candidate: &CandidateShow) -> Best {
    let mut score: f64 = 0.0;
    let mut numbered = false;
    for raw in candidate.titles() {
        let found = Title::parse(raw);
        if found.name.is_empty() {
            continue;
        }
        let fit = wanted.fit(&found);
        numbered |= matches!(fit, Fit::Same | Fit::Alike);
        score = score.max(title_score(group, wanted, raw, &found, fit));
    }

    // Format, year and state.
    if let Some(year) = group.parsed_year
        && let Some(cand_year) = candidate.season_year
    {
        if year == cand_year {
            score += 0.08;
        } else if year.abs_diff(cand_year) >= 2 {
            score -= 0.08;
        }
    }
    if let Some(format) = candidate.format.as_deref() {
        score += match (group.inferred_kind, format) {
            (GroupKind::Movie, "MOVIE") | (GroupKind::Ova, "OVA") => 0.08,
            (GroupKind::Special, "SPECIAL") => 0.06,
            (GroupKind::Series, "TV" | "ONA") => 0.04,
            (GroupKind::Series, "MOVIE") => -0.08,
            // A film would be its episode 1, and a special the episode of the same number.
            (GroupKind::Movie | GroupKind::Ova | GroupKind::Special, "TV" | "TV_SHORT") => -0.40,
            _ => 0.0,
        };
    }
    // Hardly on a disk, but some episodes are out before their day.
    if candidate.status.as_deref() == Some("NOT_YET_RELEASED") {
        score -= 0.20;
    }
    Best {
        id: candidate.anilist_id,
        score: score.clamp(0.0, 1.0),
        numbered,
    }
}

/// How well one title of a candidate fits: by the name, and then by season and part.
fn title_score(group: &LocalGroup, wanted: &Title, raw: &str, found: &Title, fit: Fit) -> f64 {
    let mut name = combined_similarity(&wanted.name, &found.name);
    if group.inferred_kind == GroupKind::Ova && !names_ova(&wanted.name) {
        let ova = format!("{} ova", wanted.name);
        name = name.max(combined_similarity(&ova, &found.name));
    }
    let numbered = match fit {
        // The number may be a part of the name after all, as in "Movie 3".
        Fit::Same => name.max(combined_similarity(&wanted.text(), &found.text())),
        Fit::Alike => name.min(0.92),
        // The way to the season goes from here.
        Fit::First => name.min(0.90),
        Fit::Other => name.min(0.60),
    };
    // "86" and "86: Eighty Six": likely the same, but other shows share a first name too.
    let first_name = raw
        .split_once(':')
        .is_some_and(|(first, _)| normalize_title(first) == wanted.name);
    if first_name && fit == Fit::Same && group.inferred_kind == GroupKind::Series {
        numbered.max(0.68)
    } else {
        numbered
    }
}

/// The show of the season or part that the group names, from the one its title was found as.
/// None when the way there is not known.
async fn follow_seasons(
    lookup: &dyn MetadataLookup,
    group: &LocalGroup,
    best: Best,
) -> Result<Option<AnilistId>, LibraryError> {
    if best.numbered {
        return Ok(Some(best.id));
    }
    let mut seasons = group.parsed_season.unwrap_or(1).max(1) - 1;
    let mut parts = group.parsed_part.unwrap_or(1).max(1) - 1;
    let mut current = best.id;
    for _ in 0..MOST_SEQUELS {
        if (seasons, parts) == (0, 0) {
            return Ok(Some(current));
        }
        let related = lookup.relations(current).await?;
        let Some(sequel) = related.iter().find(|show| show.is_next_season()) else {
            return Ok(None);
        };
        current = sequel.anilist_id;
        if seasons == 0 {
            parts -= 1;
        } else if !sequel.continues_a_season() {
            // What AniList calls a second part is no season of its own.
            seasons -= 1;
        }
    }
    Ok(None)
}

fn combined_similarity(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let dl = normalized_damerau_levenshtein(a, b);
    let set_a: std::collections::HashSet<&str> = a.split_whitespace().collect();
    let set_b: std::collections::HashSet<&str> = b.split_whitespace().collect();
    let inter = set_a.intersection(&set_b).count();
    let union = set_a.union(&set_b).count();
    let jaccard = if union == 0 {
        0.0
    } else {
        inter as f64 / union as f64
    };
    (dl * 0.55) + (jaccard * 0.45)
}
