// SPDX-License-Identifier: GPL-3.0-or-later

//! Low-level filename token, resolution, codec, episode, and season parsing helpers.

pub(super) fn harvest_block(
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

pub(super) fn looks_like_tech_block(block: &str) -> bool {
    let lower = block.to_ascii_lowercase();
    if is_crc32(&lower) {
        return true;
    }
    // Whole words: a group may be called `SubsPlease`.
    lower
        .split(|c: char| c.is_whitespace() || matches!(c, '_' | ',' | '|'))
        .any(|word| {
            parse_resolution(word).is_some()
                || parse_codec(word).is_some()
                || is_tech_stopword(word)
                || word.ends_with("-sub")
                || word.ends_with("-subs")
                || matches!(
                    word,
                    "sub" | "subs" | "movie" | "season" | "part" | "ova" | "special"
                )
        })
}

pub(super) fn is_crc32(text: &str) -> bool {
    text.len() == 8 && text.chars().all(|c| c.is_ascii_hexdigit())
}

pub(super) fn split_trailing_release_group(s: &str) -> Option<(&str, &str)> {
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

pub(super) fn normalize_separators(s: &str) -> String {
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

pub(super) fn parse_sxx_exx(lower: &str) -> Option<(u32, String)> {
    let rest = lower.strip_prefix('s')?;
    let e_pos = rest.find('e')?;
    let s_str = &rest[..e_pos];
    let e_str = &rest[e_pos + 1..];
    if s_str.is_empty() || e_str.is_empty() || !s_str.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let season: u32 = s_str.parse().ok()?;
    // Of a file with two episodes, `s01e01-e02`, the first.
    let first = e_str.split(['-', 'e']).next()?;
    let ep = parse_episode_number_token(first)?;
    Some((season, ep))
}

/// `e01`, `ep1` or `ep01v2`. A single digit after `e` may be part of a title: it counts only
/// where `single_digit` says that a number is expected.
pub(super) fn parse_marked_episode(lower: &str, single_digit: bool) -> Option<String> {
    if let Some(number) = lower.strip_prefix("ep") {
        return parse_episode_number_token(number);
    }
    let number = lower.strip_prefix('e')?;
    let digits = number.chars().take_while(char::is_ascii_digit).count();
    (digits >= 2 || single_digit).then(|| parse_episode_number_token(number))?
}

/// The number of `2nd`, `3rd` or `4th`.
pub(super) fn parse_ordinal(lower: &str) -> Option<u32> {
    let digits = ["st", "nd", "rd", "th"]
        .iter()
        .find_map(|ending| lower.strip_suffix(ending))?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

pub(super) fn parse_season_token(lower: &str) -> Option<u32> {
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

pub(super) fn extract_season_from_text(lower: &str) -> Option<u32> {
    let words: Vec<&str> = lower.split_whitespace().collect();
    for (idx, &w) in words.iter().enumerate() {
        if let Some(n) = parse_ordinal(w)
            && words.get(idx + 1) == Some(&"season")
        {
            return Some(n);
        }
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

pub(super) fn extract_part_from_text(lower: &str) -> Option<u32> {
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

pub(super) fn parse_episode_number_token(tok: &str) -> Option<String> {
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

pub(super) fn parse_resolution(lower: &str) -> Option<&'static str> {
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

pub(super) fn parse_codec(lower: &str) -> Option<&'static str> {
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

pub(super) fn is_tech_stopword(lower: &str) -> bool {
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

pub(super) fn is_version_tag(lower: &str) -> bool {
    lower.strip_prefix('v').is_some_and(|rest| {
        !rest.is_empty() && rest.len() <= 2 && rest.chars().all(|c| c.is_ascii_digit())
    })
}

pub(super) fn is_extra_filename(lower: &str) -> bool {
    has_numbered_word(lower, "ncop")
        || has_numbered_word(lower, "nced")
        || has_word(lower, "creditless")
        || has_word(lower, "pv")
        || has_word(lower, "trailer")
        || has_word(lower, "menu")
}

/// `OVA`, `OVAs`, `OVA2` and the same of `OAD`.
pub(super) fn names_ova(lower: &str) -> bool {
    ["ova", "ovas", "oad", "oads"]
        .iter()
        .any(|word| has_numbered_word(lower, word))
}

pub(super) fn names_special(lower: &str) -> bool {
    has_word(lower, "special") || has_word(lower, "specials")
}

pub(super) fn names_movie(lower: &str) -> bool {
    ["movie", "movies", "film", "films"]
        .iter()
        .any(|word| has_word(lower, word))
}

/// Whether the word is what a release adds behind a `+`, as in `Show + OVA`.
pub(super) fn is_addition(lower: &str) -> bool {
    names_ova(lower) || names_special(lower) || names_movie(lower) || lower == "extras"
}

/// `OP`, `ED` or `ED2`: the name of an opening or ending.
pub(super) fn is_theme(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    has_numbered_word(&lower, "op") && lower.starts_with("op")
        || has_numbered_word(&lower, "ed") && lower.starts_with("ed")
}

pub(super) fn parse_year_exact(text: &str) -> Option<u32> {
    if text.len() == 4 && text.chars().all(|c| c.is_ascii_digit()) {
        let y: u32 = text.parse().ok()?;
        if (1960..=2035).contains(&y) {
            return Some(y);
        }
    }
    None
}

pub(super) fn parse_small_u32(text: &str) -> Option<u32> {
    let digits: String = text.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() || digits.len() > 2 {
        return None;
    }
    digits.parse().ok()
}

pub(super) fn has_word(haystack: &str, needle: &str) -> bool {
    haystack
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w == needle)
}

/// The word alone or with a number right behind it.
fn has_numbered_word(haystack: &str, needle: &str) -> bool {
    haystack
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()) == needle)
}

pub(super) fn push_unique(list: &mut Vec<String>, item: &str) {
    if !list.iter().any(|existing| existing == item) {
        list.push(item.to_owned());
    }
}
