// SPDX-License-Identifier: GPL-3.0-or-later

//! The template of `downloads.template` (docs/06-downloads.md, Naming): what it may hold, and its
//! parts for whoever makes a name of it.

pub(super) const DEFAULT: &str = "{title}/{title} Episode {episode}.mp4";
const ENDING: &str = ".mp4";
const MOST_SEGMENTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    Title,
    TitleRomaji,
    TitleEnglish,
    /// With the whole number filled up to so many digits.
    Episode(usize),
    Mode,
    Quality,
    Year,
    AnilistId,
}

impl Token {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "title" => Self::Title,
            "title_romaji" => Self::TitleRomaji,
            "title_english" => Self::TitleEnglish,
            "episode" => Self::Episode(1),
            "episode:02" => Self::Episode(2),
            "episode:03" => Self::Episode(3),
            "mode" => Self::Mode,
            "quality" => Self::Quality,
            "year" => Self::Year,
            "anilist_id" => Self::AnilistId,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Token(Token),
}

/// The folders and, as the last segment, the file without its ending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template(Vec<Vec<Piece>>);

impl Template {
    /// None for one that `settings_set` refuses.
    pub fn parse(text: &str) -> Option<Self> {
        let segments: Vec<&str> = text.strip_suffix(ENDING)?.split('/').collect();
        if segments.len() > MOST_SEGMENTS {
            return None;
        }
        let segments = segments.into_iter().map(segment);
        let segments: Vec<_> = segments.collect::<Option<_>>()?;
        let is_episode = |piece: &Piece| matches!(piece, Piece::Token(Token::Episode(_)));
        // Anywhere: a folder for each episode is a wish like any other.
        let has_episode = segments.iter().flatten().any(is_episode);
        has_episode.then_some(Self(segments))
    }

    pub fn segments(&self) -> &[Vec<Piece>] {
        &self.0
    }
}

/// That of the setting nobody has changed.
impl Default for Template {
    fn default() -> Self {
        let text = |text: &str| Piece::Text(text.into());
        let title = Piece::Token(Token::Title);
        let episode = Piece::Token(Token::Episode(1));
        let file = vec![title.clone(), text(" Episode "), episode];
        Self(vec![vec![title], file])
    }
}

fn segment(text: &str) -> Option<Vec<Piece>> {
    if matches!(text.trim(), "" | "." | "..") || text.contains(['\\', '\0']) {
        return None;
    }
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        let (name, after) = after.split_once('}')?;
        if !before.is_empty() {
            pieces.push(literal(before)?);
        }
        pieces.push(Piece::Token(Token::named(name)?));
        rest = after;
    }
    if !rest.is_empty() {
        pieces.push(literal(rest)?);
    }
    Some(pieces)
}

fn literal(text: &str) -> Option<Piece> {
    (!text.contains('}')).then(|| Piece::Text(text.into()))
}
