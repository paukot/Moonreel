// SPDX-License-Identifier: GPL-3.0-or-later

//! Franchise- and relation-aware AniList matcher for local anime groups
//! (docs/04-local-library.md).

use async_trait::async_trait;
use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::{Database, GroupKind, LocalGroup, MatchStatus};
use strsim::normalized_damerau_levenshtein;
use unicode_normalization::UnicodeNormalization;

use crate::error::LibraryError;

const HIGH_CONFIDENCE: f64 = 0.85;
const REVIEW_CONFIDENCE: f64 = 0.65;
const BATCH_SIZE: usize = 10;

/// Minimal metadata candidate returned by `MetadataLookup` (implemented over `crates/catalog`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateShow {
    pub anilist_id: AnilistId,
    pub title_romaji: Option<String>,
    pub title_english: Option<String>,
    pub title_native: Option<String>,
    pub synonyms: Vec<String>,
    pub format: Option<String>,
    pub season_year: Option<u32>,
}

/// Minimal relation edge used to resolve `Season 2`, `Part 2`, `Movie N`, or `OVA`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedShow {
    pub anilist_id: AnilistId,
    pub relation: String,
    pub format: Option<String>,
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
}

/// Matches all unlinked, non-manual groups in `groups` against AniList and persists results.
pub async fn match_groups(
    database: &Database,
    lookup: &dyn MetadataLookup,
    groups: &[LocalGroup],
) -> Result<(u32, u32), LibraryError> {
    let to_match: Vec<&LocalGroup> = groups
        .iter()
        .filter(|g| !g.manual && g.match_status != MatchStatus::Matched)
        .collect();

    let mut matched_count = 0u32;
    let mut unmatched_count = 0u32;
    let now = unix_now();

    for chunk in to_match.chunks(BATCH_SIZE) {
        let batches = find_candidates(lookup, chunk).await?;

        for (group, candidates) in chunk.iter().zip(batches) {
            let best = pick_best_candidate(group, &candidates);
            if let Some((best_id, score)) = best {
                // If group requests Season > 1 or Part > 1 and the matched title looks like S1,
                // follow SEQUEL relations to land on the exact season/part AniList ID.
                let season_id = follow_seasons(lookup, group, best_id, &candidates).await;
                let chosen_id = season_id.unwrap_or(best_id);
                // A season that was not found is no sure match: the next scan tries again.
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
                    .is_none_or(|(_, score)| score < REVIEW_CONFIDENCE)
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

fn build_query(group: &LocalGroup) -> String {
    let mut q = group.parsed_title.clone();
    if let Some(part) = group.parsed_part
        && part > 1
        && !q.to_ascii_lowercase().contains("part")
    {
        q.push_str(&format!(" Part {part}"));
    } else if let Some(season) = group.parsed_season
        && season > 1
        && !q.to_ascii_lowercase().contains("season")
    {
        q.push_str(&format!(" Season {season}"));
    }
    q
}

pub fn pick_best_candidate(
    group: &LocalGroup,
    candidates: &[CandidateShow],
) -> Option<(AnilistId, f64)> {
    let query_norm = normalize_title(&build_query(group));
    let base_norm = normalize_title(&group.parsed_title);
    if base_norm.is_empty() {
        return None;
    }

    let mut best: Option<(AnilistId, f64)> = None;
    for candidate in candidates {
        let mut title_score: f64 = 0.0;
        for raw_title in candidate
            .title_english
            .iter()
            .chain(candidate.title_romaji.iter())
            .chain(candidate.title_native.iter())
            .chain(candidate.synonyms.iter())
        {
            let cand_norm = normalize_title(raw_title);
            if cand_norm.is_empty() {
                continue;
            }
            let s1 = combined_similarity(&query_norm, &cand_norm);
            let s2 = combined_similarity(&base_norm, &cand_norm);
            title_score = title_score.max(s1).max(s2);
        }

        // Apply format and year bonuses/penalties.
        let mut score = title_score;
        if let Some(year) = group.parsed_year
            && let Some(cand_year) = candidate.season_year
        {
            if year == cand_year {
                score += 0.08;
            } else if year.abs_diff(cand_year) >= 2 {
                score -= 0.08;
            }
        }
        if let Some(fmt) = candidate.format.as_deref() {
            match (group.inferred_kind, fmt) {
                (GroupKind::Movie, "MOVIE") => score += 0.08,
                (GroupKind::Movie, "TV" | "TV_SHORT") => score -= 0.10,
                (GroupKind::Series, "TV" | "ONA") => score += 0.04,
                (GroupKind::Series, "MOVIE") => score -= 0.08,
                (GroupKind::Ova, "OVA") => score += 0.08,
                (GroupKind::Special, "SPECIAL") => score += 0.06,
                _ => {}
            }
        }
        let clamped = score.clamp(0.0, 1.0);
        if best.is_none_or(|(_, best_score)| clamped > best_score) {
            best = Some((candidate.anilist_id, clamped));
        }
    }
    best
}

/// The show of the season or part that the group names, from the one its title was found as.
/// None when the way there is not known.
async fn follow_seasons(
    lookup: &dyn MetadataLookup,
    group: &LocalGroup,
    initial_id: AnilistId,
    candidates: &[CandidateShow],
) -> Option<AnilistId> {
    let steps = match (group.parsed_season, group.parsed_part) {
        (Some(s), _) if s > 1 => s - 1,
        (_, Some(p)) if p > 1 => p - 1,
        _ => return Some(initial_id),
    };

    // If the matched candidate's own title already mentions the season/part number, keep it!
    if let Some(cand) = candidates.iter().find(|c| c.anilist_id == initial_id) {
        let target_num = group.parsed_season.or(group.parsed_part).unwrap_or(1);
        let already_matches = cand
            .title_english
            .iter()
            .chain(cand.title_romaji.iter())
            .chain(cand.synonyms.iter())
            .any(|t| title_mentions_season_number(t, target_num));
        if already_matches {
            return Some(initial_id);
        }
    }

    let mut current = initial_id;
    for _ in 0..steps {
        let rels = match lookup.relations(current).await {
            Ok(rels) => rels,
            Err(error) => {
                tracing::warn!(group = group.id, %error, "the sequels of a show could not be read");
                return None;
            }
        };
        let sequel = rels.into_iter().find(|r| {
            r.relation == "SEQUEL"
                && matches!(r.format.as_deref(), Some("TV" | "ONA" | "TV_SHORT") | None)
        })?;
        current = sequel.anilist_id;
    }
    Some(current)
}

/// Checks whether a title explicitly names the target season/part number as a whole token
/// (avoiding false positives like matching `" 2"` inside a year `"2024"`).
fn title_mentions_season_number(title: &str, target: u32) -> bool {
    let needle = target.to_string();
    let tokens: Vec<String> = title
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect();
    if tokens.is_empty() {
        return false;
    }
    for (idx, tok) in tokens.iter().enumerate() {
        if (tok == "season" || tok == "part" || tok == "cour")
            && tokens.get(idx + 1).is_some_and(|next| next == &needle)
        {
            return true;
        }
        if tok == &format!("s{needle}") {
            return true;
        }
    }
    let ord = match target {
        2 => "2nd".to_string(),
        3 => "3rd".to_string(),
        n => format!("{n}th"),
    };
    if tokens
        .windows(2)
        .any(|w| w[0] == ord && (w[1] == "season" || w[1] == "part"))
    {
        return true;
    }
    tokens.last().is_some_and(|last| last == &needle)
}

/// Normalizes a title with NFKD decomposition, stripping diacritics and punctuation.
pub fn normalize_title(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_space = true;
    for ch in input.nfkd() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            last_space = false;
        } else if !last_space && (ch.is_whitespace() || ch.is_ascii_punctuation() || ch == '★') {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim().to_owned()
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
