// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads bridge protocol 1 (docs/04-engine-ani-cli.md, Output protocol). Only for a run that
//! exited with 0: a bridge that fails has already printed its header.

use moonreel_common::ids::{
    AnilistId, EpisodeNumber, MalId, SourceRef, SourceRefKind, SourceShow, StreamLink,
};

use moonreel_common::pack::ModeScope;

const PROTOCOL: &str = "1";
const RECORD_TAGS: [&str; 5] = ["OK", "UA", "R", "E", "L"];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("the bridge's answer has no header")]
    NoHeader,
    #[error("the header does not fit: {0:?}")]
    WrongHeader(String),
    #[error("the bridge's answer was cut off after {0} records")]
    NoTrailer(usize),
    #[error("{found} records, {announced:?} announced")]
    WrongCount { found: usize, announced: String },
    #[error("record {number} ({tag}) does not fit")]
    BadRecord { number: usize, tag: String },
}

/// The answer to `selftest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selftest {
    pub ani_cli_version: String,
    pub provider: String,
    pub mode_scope: ModeScope,
    pub user_agent: String,
}

/// One answer: the version from its header and its records, each split at the tabs.
struct Answer<'a> {
    ani_cli_version: &'a str,
    records: Vec<Vec<&'a str>>,
}

impl<'a> Answer<'a> {
    fn read(text: &'a str, operation: &str) -> Result<Self, ParseError> {
        let mut lines = text
            .split('\n')
            // An answer whose lines end with CR LF is read too.
            .map(|line| line.strip_suffix('\r').unwrap_or(line))
            // Every tab counts: neighbouring ones enclose an empty field.
            .map(|line| line.split('\t').collect::<Vec<_>>());

        let header = lines
            .find(|fields| fields[0] == "MRB")
            .ok_or(ParseError::NoHeader)?;
        let ani_cli_version = match header[..] {
            [_, PROTOCOL, named, version] if named == operation => version,
            _ => return Err(ParseError::WrongHeader(header.join("\t"))),
        };

        let mut records = Vec::new();
        for fields in lines {
            if fields[0] == "END" {
                let announced = fields.get(1).copied().unwrap_or_default();
                if announced.parse() != Ok(records.len()) {
                    return Err(ParseError::WrongCount {
                        found: records.len(),
                        announced: announced.into(),
                    });
                }
                return Ok(Self {
                    ani_cli_version,
                    records,
                });
            }
            // Anything else is upstream's chatter.
            if RECORD_TAGS.contains(&fields[0]) {
                records.push(fields);
            }
        }
        Err(ParseError::NoTrailer(records.len()))
    }

    fn map<T>(&self, read: impl Fn(&[&str]) -> Option<T>) -> Result<Vec<T>, ParseError> {
        let read_one = |(index, fields): (usize, &Vec<&str>)| {
            read(fields).ok_or_else(|| ParseError::BadRecord {
                number: index + 1,
                tag: fields[0].into(),
            })
        };
        self.records.iter().enumerate().map(read_one).collect()
    }
}

pub fn selftest(text: &str) -> Result<Selftest, ParseError> {
    let answer = Answer::read(text, "selftest")?;
    let find = |tag: &str| {
        let fields = answer.records.iter().find(|fields| fields[0] == tag);
        fields.ok_or_else(|| ParseError::BadRecord {
            number: 0,
            tag: tag.into(),
        })
    };
    let bad = |number: usize, tag: &str| ParseError::BadRecord {
        number,
        tag: tag.into(),
    };
    let (provider, mode_scope) = match find("OK")?[..] {
        [_, provider, "links"] => (provider, ModeScope::Links),
        [_, provider, "all"] => (provider, ModeScope::All),
        _ => return Err(bad(1, "OK")),
    };
    let [_, user_agent] = find("UA")?[..] else {
        return Err(bad(2, "UA"));
    };
    Ok(Selftest {
        ani_cli_version: answer.ani_cli_version.into(),
        provider: provider.into(),
        mode_scope,
        user_agent: user_agent.into(),
    })
}

pub fn search(text: &str, provider: &str) -> Result<Vec<SourceShow>, ParseError> {
    Answer::read(text, "search")?.map(|fields| match *fields {
        ["R", token, anilist_id, mal_id, title] if !token.is_empty() => Some(SourceShow {
            source_ref: SourceRef {
                provider: provider.into(),
                kind: SourceRefKind::Bridge {
                    token: token.into(),
                },
            },
            title: title.into(),
            anilist_id: anilist_id.parse().ok().map(AnilistId),
            local_id: None,
            mal_id: mal_id.parse().ok().map(MalId),
        }),
        _ => None,
    })
}

pub fn episodes(text: &str) -> Result<Vec<EpisodeNumber>, ParseError> {
    Answer::read(text, "episodes")?.map(|fields| match *fields {
        ["E", number] if !number.is_empty() => Some(EpisodeNumber(number.into())),
        _ => None,
    })
}

pub fn links(text: &str) -> Result<Vec<StreamLink>, ParseError> {
    let filled = |field: &str| (!field.is_empty()).then(|| field.to_owned());
    Answer::read(text, "links")?.map(|fields| match *fields {
        [
            "L",
            quality,
            server,
            url,
            referer,
            origin,
            hls @ ("0" | "1"),
            audio,
            subtitle,
        ] if !url.is_empty() => Some(StreamLink {
            quality: quality.into(),
            server: server.into(),
            url: url.into(),
            referer: filled(referer),
            origin: filled(origin),
            hls: hls == "1",
            audio_url: filled(audio),
            subtitle_url: filled(subtitle),
        }),
        _ => None,
    })
}
