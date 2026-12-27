// SPDX-License-Identifier: GPL-3.0-or-later

//! Bridge mode: one bridge run per operation (docs/04-engine-ani-cli.md, Bridge mode).

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, SourceShow};
use moonreel_tools::process::{Arg, Output};
use tokio_util::sync::CancellationToken;

use crate::bridge_parser::{self, ParseError, Selftest};
use crate::error::EngineError;
use crate::launcher::{Launch, Launcher};
use crate::link_choice;
use crate::messages::{self, Meaning, Run};
use crate::pack::Pack;
use crate::types::{EngineMode, Operation, Resolved};

/// Why a bridge run gave no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeFailure {
    /// The script is not the one the bridge was written for. The pack belongs in fallback mode.
    Mismatch,
    /// In fallback mode the address led to this show, which is not the one that was wanted.
    AnotherShow {
        anilist_id: Option<AnilistId>,
        title: String,
    },
    Error(EngineError),
}

impl BridgeFailure {
    fn without_query(self, query: &str) -> Self {
        match self {
            Self::Error(error) => Self::Error(error.without_query(query)),
            other => other,
        }
    }
}

/// What the user is told.
impl From<BridgeFailure> for EngineError {
    fn from(failure: BridgeFailure) -> Self {
        match failure {
            BridgeFailure::Mismatch => Self::internal(&"the bridge does not fit"),
            BridgeFailure::AnotherShow { .. } => Self::ResultShifted,
            BridgeFailure::Error(error) => error,
        }
    }
}

impl From<EngineError> for BridgeFailure {
    fn from(error: EngineError) -> Self {
        Self::Error(error)
    }
}

impl From<ParseError> for BridgeFailure {
    fn from(error: ParseError) -> Self {
        Self::Error(EngineError::ParseFailed {
            detail: error.to_string(),
        })
    }
}

pub struct Bridge {
    pub launcher: Launcher,
    pub pack: Pack,
}

impl Bridge {
    /// Compares the script with the bridge. Works offline.
    pub async fn selftest(&self, cancel: &CancellationToken) -> Result<Selftest, BridgeFailure> {
        // Without a request there is no message that depends on the mode.
        let answer = self
            .run(Operation::Selftest, Vec::new(), Mode::Sub, cancel)
            .await?;
        match answer {
            Some(text) => Ok(bridge_parser::selftest(&text)?),
            None => Err(ParseError::NoHeader.into()),
        }
    }

    pub async fn search(
        &self,
        query: &str,
        mode: Mode,
        cancel: &CancellationToken,
    ) -> Result<Vec<SourceShow>, BridgeFailure> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        let args = vec![Arg::Query(query.into()), mode_arg(mode)];
        let ran = self.run(Operation::Search, args, mode, cancel).await;
        match ran.map_err(|failure| failure.without_query(query))? {
            Some(text) => Ok(bridge_parser::search(&text, &self.pack.info.provider)?),
            None => Ok(Vec::new()),
        }
    }

    pub async fn episodes(
        &self,
        token: &str,
        mode: Mode,
        cancel: &CancellationToken,
    ) -> Result<Vec<EpisodeNumber>, BridgeFailure> {
        // The source's ID of a show names it as a title does, and is logged as one.
        let args = vec![Arg::Title(token.into()), mode_arg(mode)];
        match self.run(Operation::Episodes, args, mode, cancel).await? {
            Some(text) => Ok(bridge_parser::episodes(&text)?),
            None => Ok(Vec::new()),
        }
    }

    /// `known` is the show's episode list as far as it is known. The site answers for episodes
    /// that do not exist, so a number that is not in it is looked up once more, and `known`
    /// is then the new list.
    pub async fn resolve(
        &self,
        token: &str,
        episode: &EpisodeNumber,
        mode: Mode,
        known: &mut Vec<EpisodeNumber>,
        cancel: &CancellationToken,
    ) -> Result<Resolved, BridgeFailure> {
        if !known.contains(episode) {
            *known = self.episodes(token, mode, cancel).await?;
            if !known.contains(episode) {
                return Err(EngineError::InvalidEpisode.into());
            }
        }
        let args = vec![
            Arg::Title(token.into()),
            Arg::plain(&episode.0),
            mode_arg(mode),
        ];
        let mut links = match self.run(Operation::Resolve, args, mode, cancel).await? {
            Some(text) => bridge_parser::links(&text)?,
            None => Vec::new(),
        };
        if links.is_empty() {
            return Err(EngineError::NoSources { mode }.into());
        }
        link_choice::sort(&mut links);
        Ok(Resolved {
            links,
            anilist_id: None,
            title: None,
        })
    }

    /// Gives the bridge's output, or None when upstream says that it found nothing.
    async fn run(
        &self,
        operation: Operation,
        args: Vec<Arg>,
        mode: Mode,
        cancel: &CancellationToken,
    ) -> Result<Option<String>, BridgeFailure> {
        let Some(bridge) = self.pack.bridge() else {
            return Err(EngineError::internal(&"this pack has no bridge").into());
        };
        let name = match operation {
            Operation::Selftest => "selftest",
            Operation::Search => "search",
            Operation::Episodes => "episodes",
            Operation::Resolve => "links",
        };
        let mut all_args = vec![Arg::plain(self.pack.script()), Arg::plain(name)];
        all_args.extend(args);
        let launch = Launch {
            operation,
            mode: EngineMode::Bridge,
            script: bridge,
            args: all_args,
            capture: None,
        };
        let output = self.launcher.run(&self.pack, launch, cancel).await?;
        read_exit(operation, mode, &output)
    }
}

fn mode_arg(mode: Mode) -> Arg {
    Arg::plain(match mode {
        Mode::Sub => "sub",
        Mode::Dub => "dub",
    })
}

/// The exit code decides before the output is looked at (docs/04-engine-ani-cli.md, Exit
/// codes).
fn read_exit(
    operation: Operation,
    mode: Mode,
    output: &Output,
) -> Result<Option<String>, BridgeFailure> {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let known = || messages::known_message(&stderr, Run::bridge(mode));
    let error = match output.code {
        Some(0) => return Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned())),
        Some(1) => match known() {
            Some(Meaning::Empty | Meaning::ListCaptured) => return Ok(None),
            Some(Meaning::Error(error)) => error,
            None => messages::unknown_failure(&stderr, output.code),
        },
        // A failed request ends like a missing dub, and only the message tells them apart.
        Some(3) if operation == Operation::Resolve => match known() {
            Some(Meaning::Error(error)) => error,
            _ => EngineError::NoSources { mode },
        },
        Some(64) => EngineError::internal(&"the bridge refused its arguments"),
        Some(69) => EngineError::DependencyMissing {
            program: messages::strip_ansi(&stderr)
                .lines()
                .find_map(|line| line.strip_prefix("missing: "))
                .unwrap_or("curl")
                .to_owned(),
        },
        Some(70) => return Err(BridgeFailure::Mismatch),
        code => messages::unknown_failure(&stderr, code),
    };
    Err(error.into())
}
