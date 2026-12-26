// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads what a run of the complete script leaves behind: the list the menu stand-in
//! captured, the links of the debug player and the history file
//! (docs/04-engine-ani-cli.md, Fallback mode).

use moonreel_common::ids::{AnilistId, EpisodeNumber, StreamLink};

use crate::error::EngineError;

/// A list that was offered in a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Captured {
    /// Each with the number that `-S` takes.
    Shows(Vec<(u32, String)>),
    Episodes(Vec<EpisodeNumber>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryLine {
    pub episode: EpisodeNumber,
    pub anilist_id: Option<AnilistId>,
    pub title: String,
}

fn failed(detail: String) -> EngineError {
    EngineError::ParseFailed { detail }
}

/// Lines without their end. Git for Windows' tools may write CR LF.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(|line| line.trim_end_matches('\r'))
}

pub fn captured(text: &str) -> Result<Captured, EngineError> {
    let mut lines = lines(text);
    let prompt = lines
        .next()
        .and_then(|line| line.strip_prefix("PROMPT\t"))
        .ok_or_else(|| failed("the captured menu has no prompt".into()))?;
    let choices = lines.filter(|line| !line.is_empty());
    match prompt.trim() {
        "Select anime:" => choices
            .map(|line| {
                let (number, title) = line.split_once(' ').unwrap_or((line, ""));
                let number = number.parse().ok().filter(|number| *number > 0);
                let number = number.ok_or_else(|| failed("a show without a number".into()))?;
                Ok((number, title.replace(['\t', '\r'], " ")))
            })
            .collect::<Result<_, _>>()
            .map(Captured::Shows),
        "Select episode:" => choices
            .map(|line| match line {
                number if is_episode(number) => Ok(EpisodeNumber(number.into())),
                _ => Err(failed("an episode that is not a number".into())),
            })
            .collect::<Result<_, _>>()
            .map(Captured::Episodes),
        _ => Err(failed(format!("an unknown menu: {prompt:?}"))),
    }
}

/// The script also takes ranges and -1 where one episode is meant, so nothing else may get
/// through to it.
pub fn is_episode(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit())
        && text.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// The links of the debug player, in its order. None when it did not run.
pub fn links(stdout: &str) -> Result<Option<Vec<StreamLink>>, EngineError> {
    let mut lines = lines(stdout).skip_while(|line| *line != "All links:");
    if lines.next().is_none() {
        return Ok(None);
    }
    let mut found = Vec::new();
    for line in lines {
        if line == "Selected link:" {
            return if found.is_empty() {
                Err(failed("no line of the link list can be read".into()))
            } else {
                Ok(Some(found))
            };
        }
        found.extend(link(line));
    }
    Err(failed("the link list was cut off".into()))
}

/// `<quality> <server> ><url>|<referer>|<origin>|<hls>|<audio>|<subtitles>`, read as the bridge
/// reads it: the address may hold `|` and `>`, so the other fields are split off from the right.
fn link(line: &str) -> Option<StreamLink> {
    let (head, rest) = line.split_once('>')?;
    let mut fields = rest.rsplitn(6, '|');
    let subtitle = fields.next()?;
    let audio = fields.next()?;
    let hls = match fields.next()? {
        "1" => true,
        "" | "0" => false,
        _ => return None,
    };
    let origin = fields.next()?;
    let referer = fields.next()?;
    let url = fields.next().filter(|url| !url.is_empty())?;
    let (quality, server) = head.split_once(' ').unwrap_or((head, ""));
    let filled = |field: &str| (!field.is_empty()).then(|| field.to_owned());
    Some(StreamLink {
        quality: quality.into(),
        server: server.strip_suffix(' ').unwrap_or(server).into(),
        url: url.into(),
        referer: filled(referer),
        origin: filled(origin),
        hls,
        audio_url: filled(audio),
        subtitle_url: filled(subtitle),
    })
}

/// The last line of the history file, which belongs to what was just resolved.
pub fn last_played(history: &str) -> Option<HistoryLine> {
    let line = lines(history).filter(|line| !line.is_empty()).last()?;
    let mut fields = line.splitn(3, '\t');
    let episode = fields.next().filter(|number| is_episode(number))?;
    let id = fields.next()?;
    Some(HistoryLine {
        episode: EpisodeNumber(episode.into()),
        anilist_id: id
            .strip_prefix("al:")
            .and_then(|id| id.parse().ok())
            .map(AnilistId),
        title: fields.next()?.replace('\t', " "),
    })
}

/// The user agent the script passes to curl, from its line `agent="…"`.
pub fn user_agent(script: &str) -> Option<String> {
    let value = lines(script).find_map(|line| line.strip_prefix("agent=\""))?;
    let (value, _) = value.split_once('"')?;
    // Anything that the shell would still replace is not the value.
    (!value.is_empty() && !value.contains(['$', '`', '\\'])).then(|| value.to_owned())
}
