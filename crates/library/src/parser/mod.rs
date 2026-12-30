// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure anime filename and folder parser (docs/04-local-library.md).
//!
//! Designed against real-world anime release conventions: bracketed release groups,
//! dot/underscore scene names, `S01E01` and `13.5` decimal episodes, ` - 03 V2`,
//! `Part 2`, alternate cuts (`- color`), `Extras/`, and standalone movie files.

use moonreel_common::ids::EpisodeNumber;
use moonreel_storage::{GroupKind, MediaFileKind};

/// Video file extensions recognized by the scanner.
pub const VIDEO_EXTENSIONS: &[&str] = &["mkv", "mp4", "webm", "avi", "m4v", "mov", "ts"];

/// Sidecar subtitle extensions matched beside video files.
pub const SUBTITLE_EXTENSIONS: &[&str] = &["ass", "ssa", "srt", "vtt", "sub"];

/// Folder names that hold extras/bonuses attached to the parent show/season.
const EXTRA_DIR_NAMES: &[&str] = &[
    "extras",
    "extra",
    "bonus",
    "ncop",
    "nced",
    "op",
    "ed",
    "pv",
    "cm",
    "menus",
    "menu",
    "trailers",
    "promos",
    "credits",
    "creditless",
    "scans",
    "ost",
];

/// Parsed metadata from a single video filename (stem without extension).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFile {
    pub title: String,
    pub season: Option<u32>,
    pub part: Option<u32>,
    pub year: Option<u32>,
    pub episode: Option<EpisodeNumber>,
    pub kind: MediaFileKind,
    pub variant: Option<String>,
    pub resolution: Option<String>,
    pub audio_tags: Option<String>,
    pub video_codec: Option<String>,
    pub release_group: Option<String>,
}

/// Parsed metadata from a folder name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFolder {
    pub title: String,
    /// Whether the name tells which show it is: `Season 2` and `OVA` do not.
    pub names_show: bool,
    pub season: Option<u32>,
    pub part: Option<u32>,
    pub year: Option<u32>,
    pub inferred_kind: GroupKind,
    pub release_group: Option<String>,
}

pub fn is_video_extension(ext: &str) -> bool {
    let lower = ext.to_ascii_lowercase();
    VIDEO_EXTENSIONS.contains(&lower.as_str())
}

pub fn is_subtitle_extension(ext: &str) -> bool {
    let lower = ext.to_ascii_lowercase();
    SUBTITLE_EXTENSIONS.contains(&lower.as_str())
}

pub fn is_extra_dir_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    EXTRA_DIR_NAMES.contains(&lower.as_str())
}

/// Parses a folder name (e.g. `Secrets of the Silent Witch S01 1080p Dual Audio WEBRip DD+ x265-EMBER`).
pub fn parse_folder_name(name: &str) -> ParsedFolder {
    let mut parsed = parse_common(name, None);
    let lower = name.to_ascii_lowercase();
    // What comes behind a `+` is there besides the show: `Show S01+OVA` is a series.
    let main = lower.split('+').next().unwrap_or(&lower);
    let inferred_kind = if names_movie(main) {
        GroupKind::Movie
    } else if names_ova(main) {
        GroupKind::Ova
    } else if names_special(main) || parsed.season == Some(0) {
        GroupKind::Special
    } else {
        GroupKind::Series
    };
    let names_show = names_show(&parsed.title);
    if parsed.title.is_empty() {
        parsed.title = name.trim().to_owned();
    }
    ParsedFolder {
        title: parsed.title,
        names_show,
        season: parsed.season,
        part: parsed.part,
        year: parsed.year,
        inferred_kind,
        release_group: parsed.release_group,
    }
}

/// Where a video lies, which decides what its name can mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// By itself: a number in the name belongs to the title, as in `Mob Psycho 100`.
    Alone,
    /// In a folder with other videos: a number without a mark counts them.
    Series,
    /// In a folder for extras, where nothing is an episode.
    Extras,
}

/// Parses a video filename stem (without `.mkv` / `.mp4`).
pub fn parse_video_stem(stem: &str, place: Place) -> ParsedFile {
    let mut parsed = parse_common(stem, Some(place));
    let lower = stem.to_ascii_lowercase();

    // `Show - ED` beside the episodes of a show.
    let theme_of = parsed
        .title
        .rsplit_once(" - ")
        .filter(|(_, last)| parsed.episode.is_none() && is_theme(last))
        .map(|(show, _)| show.to_owned());

    let kind = if place == Place::Extras || theme_of.is_some() || is_extra_filename(&lower) {
        MediaFileKind::Extra
    } else if names_ova(&lower) {
        MediaFileKind::Ova
    } else if parsed.episode.is_none()
        && (has_word(&lower, "movie") || has_word(&lower, "film") || parsed.year.is_some())
    {
        MediaFileKind::Movie
    } else if let Some(episode) = &parsed.episode {
        if parsed.season == Some(0) || episode.0.contains('.') || episode.0 == "0" {
            MediaFileKind::Special
        } else {
            MediaFileKind::Episode
        }
    } else {
        MediaFileKind::Movie
    };

    if let Some(show) = theme_of {
        parsed.title = show;
    }
    if parsed.title.is_empty() {
        parsed.title = stem.trim().to_owned();
    }

    ParsedFile {
        title: parsed.title,
        season: parsed.season,
        part: parsed.part,
        year: parsed.year,
        episode: parsed.episode,
        kind,
        variant: parsed.variant,
        resolution: parsed.resolution,
        audio_tags: parsed.audio_tags,
        video_codec: parsed.video_codec,
        release_group: parsed.release_group,
    }
}

struct CommonParse {
    title: String,
    season: Option<u32>,
    part: Option<u32>,
    year: Option<u32>,
    episode: Option<EpisodeNumber>,
    variant: Option<String>,
    resolution: Option<String>,
    audio_tags: Option<String>,
    video_codec: Option<String>,
    release_group: Option<String>,
}

/// `place` is None for the name of a folder, which has no episode.
fn parse_common(raw: &str, place: Option<Place>) -> CommonParse {
    let extract_episode = place.is_some();
    let mut release_group: Option<String> = None;
    let mut resolution: Option<String> = None;
    let mut video_codec: Option<String> = None;
    let mut audio_parts: Vec<String> = Vec::new();
    let mut season: Option<u32> = None;
    let mut part: Option<u32> = None;
    let mut year: Option<u32> = None;
    let mut episode: Option<EpisodeNumber> = None;
    let mut variant: Option<String> = None;

    // 1. Extract leading [Group] if present.
    let mut working = raw.trim().to_owned();
    if working.starts_with('[')
        && let Some(end) = working.find(']')
    {
        let group = working[1..end].trim();
        if !group.is_empty() && !looks_like_tech_block(group) {
            release_group = Some(group.to_owned());
        }
        working = working[end + 1..].trim().to_owned();
    }

    // 2. Scan and strip [...] and (...) blocks, harvesting technical metadata, season/part/year.
    let mut stripped = String::with_capacity(working.len());
    let chars: Vec<char> = working.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '[' || ch == '(' {
            let close = if ch == '[' { ']' } else { ')' };
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == close) {
                let inner: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                let inner_trim = inner.trim();
                harvest_block(
                    inner_trim,
                    &mut resolution,
                    &mut video_codec,
                    &mut audio_parts,
                    &mut season,
                    &mut part,
                    &mut year,
                );
                stripped.push(' ');
                i += rel_end + 2;
                continue;
            }
        }
        stripped.push(ch);
        i += 1;
    }

    // 3. Detect trailing scene release group (`-EMBER`, `-VARYG`, `-Kawatare`, `-ToonsHub`).
    // Only when preceded by a technical token (like x265-EMBER or H.264-VARYG).
    if release_group.is_none()
        && let Some((head, tail)) = split_trailing_release_group(&stripped)
    {
        release_group = Some(tail.to_owned());
        stripped = head.to_owned();
    }

    // 4. Normalize underscores and scene dots (dots are converted to spaces when the string is
    // dot-delimited, e.g. `Chainsmoker.Cat.S01.1080p...`, while preserving decimal numbers like
    // `Ver1.1a` or `13.5` or `H.264` / `5.1`).
    let normalized = normalize_separators(&stripped);

    // 5. Tokenize and scan for SxxExx, standalone episode markers, technical tokens, season/part/year.
    let tokens: Vec<String> = normalized
        .split_whitespace()
        .map(ToOwned::to_owned)
        .collect();

    let mut title_end = tokens.len();
    let mut ep_token_idx: Option<usize> = None;

    for (idx, tok) in tokens.iter().enumerate() {
        let lower = tok.to_ascii_lowercase();

        // Check SxxExx (e.g. S01E13, S01E13.5, S2E04)
        if let Some((s, ep)) = parse_sxx_exx(&lower) {
            if season.is_none() {
                season = Some(s);
            }
            if extract_episode && episode.is_none() {
                episode = Some(EpisodeNumber(ep));
                ep_token_idx = Some(idx);
            }
            title_end = title_end.min(idx);
            continue;
        }

        // Check season range like S01-S03+OVA or S01+Movies+OVA
        if let Some(s) = parse_season_token(&lower) {
            if season.is_none() {
                season = Some(s);
            }
            title_end = title_end.min(idx);
            continue;
        }

        // Check "2nd Season"
        if let Some(num) = parse_ordinal(&lower)
            && tokens
                .get(idx + 1)
                .is_some_and(|next| next.eq_ignore_ascii_case("season"))
        {
            if season.is_none() {
                season = Some(num);
            }
            title_end = title_end.min(idx);
            continue;
        }

        // Check "Season N" or "Part N" or "Cour N"
        if (lower == "season" || lower == "part" || lower == "cour")
            && let Some(next) = tokens.get(idx + 1)
            && let Some(num) = parse_small_u32(next)
        {
            if lower == "season" && season.is_none() {
                season = Some(num);
            } else if (lower == "part" || lower == "cour") && part.is_none() {
                part = Some(num);
            }
            title_end = title_end.min(idx);
            continue;
        }

        // Check resolution
        if let Some(res) = parse_resolution(&lower) {
            if resolution.is_none() {
                resolution = Some(res.to_owned());
            }
            title_end = title_end.min(idx);
            continue;
        }

        // Check video codec
        if let Some(codec) = parse_codec(&lower) {
            if video_codec.is_none() {
                video_codec = Some(codec.to_owned());
            }
            title_end = title_end.min(idx);
            continue;
        }

        // Check audio / source / tech stop-words
        if is_tech_stopword(&lower) {
            if lower == "dual"
                && tokens
                    .get(idx + 1)
                    .is_some_and(|n| n.eq_ignore_ascii_case("audio"))
            {
                push_unique(&mut audio_parts, "Dual Audio");
            } else if lower == "multi" || lower == "msubs" || lower == "multi-subs" {
                push_unique(&mut audio_parts, "Multi-Subs");
            }
            title_end = title_end.min(idx);
            continue;
        }

        // Check "Show + OVA", and "Complete" or "Batch" where nothing of a title follows
        let next = tokens.get(idx + 1).map(|next| next.to_ascii_lowercase());
        if idx > 0
            && (lower == "+" && next.as_deref().is_some_and(is_addition)
                || matches!(lower.as_str(), "complete" | "batch")
                    && next.as_deref().is_none_or(ends_a_title))
        {
            title_end = title_end.min(idx);
            continue;
        }

        // Check 4-digit year (1960..=2035) when not the very first token
        if idx > 0
            && let Some(y) = parse_year_exact(&lower)
        {
            if year.is_none() {
                year = Some(y);
            }
            title_end = title_end.min(idx);
            continue;
        }
    }

    // 6. If no SxxExx was found and we want an episode, look for ` - 03` or ` - 03 V2` or `EP 12`.
    if extract_episode && episode.is_none() {
        for idx in 0..tokens.len() {
            let tok = &tokens[idx];
            let expected = place == Some(Place::Series) || idx > 0 && tokens[idx - 1] == "-";
            if let Some(ep) = parse_marked_episode(&tok.to_ascii_lowercase(), expected) {
                episode = Some(EpisodeNumber(ep));
                ep_token_idx = Some(idx);
                title_end = title_end.min(idx);
                break;
            }
            if tok == "-"
                && let Some(next) = tokens.get(idx + 1)
                && let Some(ep) = parse_episode_number_token(next)
            {
                // Avoid treating `Movie 3 - ...` or `Part 2` as an episode; here `-` precedes the number.
                episode = Some(EpisodeNumber(ep));
                ep_token_idx = Some(idx + 1);
                title_end = title_end.min(idx);
                break;
            }
            let lower = tok.to_ascii_lowercase();
            if (lower == "ep" || lower == "ep." || lower == "episode")
                && let Some(next) = tokens.get(idx + 1)
                && let Some(ep) = parse_episode_number_token(next)
            {
                episode = Some(EpisodeNumber(ep));
                ep_token_idx = Some(idx + 1);
                title_end = title_end.min(idx);
                break;
            }
        }
    }

    // Several videos in one folder: `01`, `01 - Title` and `Show 01` count them.
    if place == Some(Place::Series)
        && episode.is_none()
        && !tokens
            .iter()
            .any(|tok| names_movie(&tok.to_ascii_lowercase()))
    {
        let last = title_end.checked_sub(1);
        for idx in [Some(0), last].into_iter().flatten() {
            let number = tokens
                .get(idx)
                .and_then(|tok| parse_episode_number_token(tok.trim_end_matches('.')));
            if let Some(ep) = number {
                episode = Some(EpisodeNumber(ep));
                ep_token_idx = Some(idx);
                title_end = idx;
                break;
            }
        }
    }

    // 7. Check for variant label after episode token (e.g. `S01E10 - color` or `03 V2`).
    if let Some(ep_idx) = ep_token_idx {
        let mut after = &tokens[ep_idx + 1..];
        if after.first().is_some_and(|t| t == "-") {
            after = &after[1..];
        }
        let mut var_tokens = Vec::new();
        for tok in after {
            let lower = tok.to_ascii_lowercase();
            if parse_resolution(&lower).is_some()
                || parse_codec(&lower).is_some()
                || is_tech_stopword(&lower)
            {
                break;
            }
            if is_version_tag(&lower) {
                // Revision tag like V2: only record as variant if no other variant exists
                if var_tokens.is_empty() {
                    var_tokens.push(tok.to_ascii_uppercase());
                }
                break;
            }
            var_tokens.push(tok.clone());
        }
        if !var_tokens.is_empty() {
            variant = Some(var_tokens.join(" "));
        }
    }

    // 8. Build clean title from `tokens[..title_end]`, trimming trailing dashes/separators.
    let mut title_tokens = tokens[..title_end].to_vec();
    while title_tokens
        .last()
        .is_some_and(|t| t == "-" || t == "+" || t == "_" || t == "|")
    {
        title_tokens.pop();
    }
    while title_tokens
        .first()
        .is_some_and(|t| t == "-" || t == "+" || t == "_" || t == "|")
    {
        title_tokens.remove(0);
    }

    // Strip trailing standalone "v2" from title (e.g. `MARRIAGETOXIN S01 v2`)
    if title_tokens
        .last()
        .is_some_and(|t| is_version_tag(&t.to_ascii_lowercase()))
    {
        title_tokens.pop();
    }

    let title = title_tokens.join(" ").trim().to_owned();
    let audio_tags = if audio_parts.is_empty() {
        None
    } else {
        Some(audio_parts.join(", "))
    };

    CommonParse {
        title,
        season,
        part,
        year,
        episode,
        variant,
        resolution,
        audio_tags,
        video_codec,
        release_group,
    }
}

/// Whether anything is left of a folder's title without the words for a kind and a number
/// that only sorts the folder, as in `02. Movies`.
fn names_show(title: &str) -> bool {
    let mut words = title.split_whitespace().peekable();
    words.next_if(|word| {
        word.strip_suffix('.')
            .is_some_and(|number| parse_episode_number_token(number).is_some())
    });
    words.any(|word| {
        let lower = word.to_ascii_lowercase();
        lower != "series" && lower != "tv" && !is_addition(&lower)
    })
}

/// Whether a word tells of the release and not of the show.
fn ends_a_title(lower: &str) -> bool {
    matches!(lower, "-" | "+")
        || is_version_tag(lower)
        || is_tech_stopword(lower)
        || parse_resolution(lower).is_some()
        || parse_codec(lower).is_some()
        || parse_season_token(lower).is_some()
}

mod tokens;
use tokens::*;
