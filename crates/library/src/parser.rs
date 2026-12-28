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
    let mut parsed = parse_common(name, false);
    let lower = name.to_ascii_lowercase();
    let inferred_kind = if has_word(&lower, "movie") || has_word(&lower, "film") {
        GroupKind::Movie
    } else if has_word(&lower, "ova") || has_word(&lower, "oad") {
        GroupKind::Ova
    } else if has_word(&lower, "special") || has_word(&lower, "specials") {
        GroupKind::Special
    } else {
        GroupKind::Series
    };
    if parsed.title.is_empty() {
        parsed.title = name.trim().to_owned();
    }
    ParsedFolder {
        title: parsed.title,
        season: parsed.season,
        part: parsed.part,
        year: parsed.year,
        inferred_kind,
        release_group: parsed.release_group,
    }
}

/// Parses a video filename stem (without `.mkv` / `.mp4`).
/// `in_extras_dir` forces `MediaFileKind::Extra`.
pub fn parse_video_stem(stem: &str, in_extras_dir: bool) -> ParsedFile {
    let mut parsed = parse_common(stem, true);
    let lower = stem.to_ascii_lowercase();

    let kind = if in_extras_dir || is_extra_filename(&lower) {
        MediaFileKind::Extra
    } else if has_word(&lower, "ova") || has_word(&lower, "oad") {
        MediaFileKind::Ova
    } else if parsed.episode.is_none()
        && (has_word(&lower, "movie") || has_word(&lower, "film") || parsed.year.is_some())
    {
        MediaFileKind::Movie
    } else if parsed.episode.is_some() {
        if parsed
            .episode
            .as_ref()
            .is_some_and(|ep| ep.0.contains('.') || ep.0 == "0")
        {
            MediaFileKind::Special
        } else {
            MediaFileKind::Episode
        }
    } else {
        MediaFileKind::Movie
    };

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

fn parse_common(raw: &str, extract_episode: bool) -> CommonParse {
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
                // Keep parenthetical subtitle/alt title only if it does NOT look like technical/season/year metadata
                let keep_parens = ch == '('
                    && !looks_like_tech_block(inner_trim)
                    && parse_year_exact(inner_trim).is_none()
                    && extract_season_from_text(inner_trim).is_none()
                    && extract_part_from_text(inner_trim).is_none();
                if keep_parens && !inner_trim.is_empty() {
                    // Drop alt English titles in parens like "(Terror in Resonance)" from folder/file title
                    // so AniList searches cleanly on the primary title.
                }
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

fn harvest_block(
    block: &str,
    resolution: &mut Option<String>,
    video_codec: &mut Option<String>,
    audio_parts: &mut Vec<String>,
    season: &mut Option<u32>,
    part: &mut Option<u32>,
    year: &mut Option<u32>,
) {
    let lower = block.to_ascii_lowercase();
    if let Some(y) = parse_year_exact(&lower) {
        if year.is_none() {
            *year = Some(y);
        }
        return;
    }
    if let Some(s) = extract_season_from_text(&lower)
        && season.is_none()
    {
        *season = Some(s);
    }
    if let Some(p) = extract_part_from_text(&lower)
        && part.is_none()
    {
        *part = Some(p);
    }
    if lower.contains("dual audio") || lower.contains("dual-audio") {
        push_unique(audio_parts, "Dual Audio");
    }
    if lower.contains("multi-sub") || lower.contains("multi sub") || lower.contains("msubs") {
        push_unique(audio_parts, "Multi-Subs");
    } else if lower.contains("eng-sub") || lower.contains("eng sub") {
        push_unique(audio_parts, "Eng-Subs");
    }
    for tok in block.split(|c: char| c.is_whitespace() || c == '_' || c == ',' || c == '|') {
        let tl = tok.trim().to_ascii_lowercase();
        if tl.is_empty() {
            continue;
        }
        if resolution.is_none()
            && let Some(res) = parse_resolution(&tl)
        {
            *resolution = Some(res.to_owned());
        }
        if video_codec.is_none()
            && let Some(codec) = parse_codec(&tl)
        {
            *video_codec = Some(codec.to_owned());
        }
    }
}

fn looks_like_tech_block(block: &str) -> bool {
    let lower = block.to_ascii_lowercase();
    if is_crc32(&lower) {
        return true;
    }
    let keywords = [
        "1080p", "2160p", "720p", "480p", "4k", "bd", "bdrip", "bluray", "webrip", "web-dl",
        "hevc", "x265", "x264", "h.264", "h264", "av1", "10bit", "10-bit", "dual", "multi", "sub",
        "aac", "flac", "dd+", "cam", "jpn", "eng", "movie", "season", "part", "ova", "special",
    ];
    keywords.iter().any(|kw| lower.contains(kw))
}

fn is_crc32(text: &str) -> bool {
    text.len() == 8 && text.chars().all(|c| c.is_ascii_hexdigit())
}

fn split_trailing_release_group(s: &str) -> Option<(&str, &str)> {
    let (head, tail) = s.rsplit_once('-')?;
    let tail = tail.trim();
    if tail.is_empty()
        || tail.contains(' ')
        || tail.len() > 24
        || !tail.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    // Confirm the token immediately before `-` is a codec or release tech tag (e.g. `x265`, `H.264`, `MSubs`).
    let prev = head
        .split(|c: char| c.is_whitespace() || c == '.')
        .next_back()?;
    let prev_lower = prev.to_ascii_lowercase();
    if parse_codec(&prev_lower).is_some()
        || prev_lower == "264"
        || prev_lower == "265"
        || prev_lower == "msubs"
        || prev_lower == "aac"
        || prev_lower == "flac"
        || prev_lower == "webrip"
        || prev_lower == "web-dl"
        || prev_lower == "bluray"
    {
        Some((head, tail))
    } else {
        None
    }
}

fn normalize_separators(s: &str) -> String {
    // Replace underscores with spaces first.
    let mut out = s.replace('_', " ");
    // If the string has many dots and very few spaces, treat dots as word separators
    // while keeping decimal numbers (e.g. `13.5`, `1.1a`, `5.1`, `2.0`, `H.264`).
    let dots = out.chars().filter(|&c| c == '.').count();
    let spaces = out.chars().filter(|&c| c == ' ').count();
    if dots >= 3 && dots > spaces {
        let chars: Vec<char> = out.chars().collect();
        let mut rebuilt = String::with_capacity(out.len());
        for (idx, &ch) in chars.iter().enumerate() {
            if ch == '.' {
                let prev = idx.checked_sub(1).and_then(|i| chars.get(i)).copied();
                let next = chars.get(idx + 1).copied();
                let rest: String = chars[idx + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                let rest_lower = rest.to_ascii_lowercase();
                let before: String = chars[..idx]
                    .iter()
                    .rev()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                let before_lower = before.to_ascii_lowercase();
                let is_resolution_after = parse_resolution(&rest_lower).is_some();
                let is_season_or_year_before = parse_season_token(&before_lower).is_some()
                    || parse_year_exact(&before_lower).is_some();
                let keep_dot = !is_resolution_after
                    && !is_season_or_year_before
                    && (matches!(
                        (prev, next),
                        (Some(p), Some(n)) if p.is_ascii_digit() && n.is_ascii_digit()
                    ) || matches!((prev, next), (Some('H' | 'h'), Some('2'))));
                if keep_dot {
                    rebuilt.push('.');
                } else {
                    rebuilt.push(' ');
                }
            } else {
                rebuilt.push(ch);
            }
        }
        out = rebuilt;
    }
    out
}

fn parse_sxx_exx(lower: &str) -> Option<(u32, String)> {
    let rest = lower.strip_prefix('s')?;
    let e_pos = rest.find('e')?;
    let s_str = &rest[..e_pos];
    let e_str = &rest[e_pos + 1..];
    if s_str.is_empty() || e_str.is_empty() || !s_str.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let season: u32 = s_str.parse().ok()?;
    let ep = parse_episode_number_token(e_str)?;
    Some((season, ep))
}

fn parse_season_token(lower: &str) -> Option<u32> {
    // Matches `s01`, `s2`, `s01-s03+ova`, `s01+movies+ova`
    let rest = lower.strip_prefix('s')?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() || digits.len() > 2 {
        return None;
    }
    let after = &rest[digits.len()..];
    if after.is_empty() || after.starts_with('-') || after.starts_with('+') {
        digits.parse().ok()
    } else {
        None
    }
}

fn extract_season_from_text(lower: &str) -> Option<u32> {
    let words: Vec<&str> = lower.split_whitespace().collect();
    for (idx, &w) in words.iter().enumerate() {
        if (w == "season" || w == "seasons")
            && let Some(&next) = words.get(idx + 1)
        {
            let digits: String = next.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(n) = digits.parse::<u32>() {
                return Some(n);
            }
        }
        if let Some(n) = parse_season_token(w) {
            return Some(n);
        }
    }
    None
}

fn extract_part_from_text(lower: &str) -> Option<u32> {
    let words: Vec<&str> = lower.split_whitespace().collect();
    for (idx, &w) in words.iter().enumerate() {
        if (w == "part" || w == "cour")
            && let Some(&next) = words.get(idx + 1)
            && let Some(n) = parse_small_u32(next)
        {
            return Some(n);
        }
    }
    None
}

fn parse_episode_number_token(tok: &str) -> Option<String> {
    // Handles `01`, `13`, `13.5`, `01v2` -> `"1"`, `"13"`, `"13.5"`, `"1"`
    let lower = tok.to_ascii_lowercase();
    let base = match lower.find('v') {
        Some(pos)
            if pos > 0
                && lower[pos + 1..].chars().all(|c| c.is_ascii_digit())
                && !lower[pos + 1..].is_empty() =>
        {
            &lower[..pos]
        }
        _ => lower.as_str(),
    };
    if base.is_empty() {
        return None;
    }
    if let Some((whole, frac)) = base.split_once('.') {
        if whole.is_empty()
            || frac.is_empty()
            || !whole.chars().all(|c| c.is_ascii_digit())
            || !frac.chars().all(|c| c.is_ascii_digit())
        {
            return None;
        }
        let whole_num: u32 = whole.parse().ok()?;
        Some(format!("{whole_num}.{frac}"))
    } else if base.chars().all(|c| c.is_ascii_digit()) && base.len() <= 4 {
        let num: u32 = base.parse().ok()?;
        // Avoid misreading a 4-digit year as an episode number
        if (1950..=2099).contains(&num) {
            return None;
        }
        Some(num.to_string())
    } else {
        None
    }
}

fn parse_resolution(lower: &str) -> Option<&'static str> {
    if lower.contains("2160p") || lower == "4k" || lower == "uhd" {
        Some("2160p")
    } else if lower.contains("1080p") {
        Some("1080p")
    } else if lower.contains("720p") {
        Some("720p")
    } else if lower.contains("480p") {
        Some("480p")
    } else {
        None
    }
}

fn parse_codec(lower: &str) -> Option<&'static str> {
    if lower.contains("x265")
        || lower.contains("hevc")
        || lower.contains("h265")
        || lower.contains("h.265")
    {
        Some("HEVC")
    } else if lower.contains("av1") {
        Some("AV1")
    } else if lower.contains("x264")
        || lower.contains("h264")
        || lower.contains("h.264")
        || lower == "avc"
    {
        Some("H.264")
    } else {
        None
    }
}

fn is_tech_stopword(lower: &str) -> bool {
    matches!(
        lower,
        "webrip"
            | "web-dl"
            | "webdl"
            | "bluray"
            | "blu-ray"
            | "bdrip"
            | "bd"
            | "dvdrip"
            | "camrip"
            | "cam"
            | "hdrip"
            | "dual"
            | "multi"
            | "msubs"
            | "multi-subs"
            | "10bit"
            | "10-bit"
            | "bits"
            | "dd+"
            | "dd+5.1"
            | "ddp"
            | "ddp5.1"
            | "ddp2.0"
            | "dd"
            | "aac"
            | "aac2.0"
            | "flac"
            | "opus"
            | "nf"
            | "iq"
            | "cr"
            | "amzn"
            | "jpn"
            | "eng"
            | "remux"
    )
}

fn is_version_tag(lower: &str) -> bool {
    lower.strip_prefix('v').is_some_and(|rest| {
        !rest.is_empty() && rest.len() <= 2 && rest.chars().all(|c| c.is_ascii_digit())
    })
}

fn is_extra_filename(lower: &str) -> bool {
    has_word(lower, "ncop")
        || has_word(lower, "nced")
        || has_word(lower, "creditless")
        || has_word(lower, "pv")
        || has_word(lower, "trailer")
        || has_word(lower, "menu")
}

fn parse_year_exact(text: &str) -> Option<u32> {
    if text.len() == 4 && text.chars().all(|c| c.is_ascii_digit()) {
        let y: u32 = text.parse().ok()?;
        if (1960..=2035).contains(&y) {
            return Some(y);
        }
    }
    None
}

fn parse_small_u32(text: &str) -> Option<u32> {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() || digits.len() > 2 {
        return None;
    }
    digits.parse().ok()
}

fn has_word(haystack: &str, needle: &str) -> bool {
    haystack
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w == needle)
}

fn push_unique(list: &mut Vec<String>, item: &str) {
    if !list.iter().any(|existing| existing == item) {
        list.push(item.to_owned());
    }
}
