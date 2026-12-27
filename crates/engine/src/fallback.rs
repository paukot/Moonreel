// SPDX-License-Identifier: GPL-3.0-or-later

//! Fallback mode: the complete, untouched script, driven from outside
//! (docs/04-engine-ani-cli.md, Fallback mode).

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, SourceRef, SourceRefKind, SourceShow};
use moonreel_tools::process::Arg;
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

use crate::bridge::BridgeFailure;
use crate::env::{Capture, EngineEnv};
use crate::error::EngineError;
use crate::fallback_parser::{self as parser, Captured, HistoryLine};
use crate::launcher::{Launch, Launcher, OUTPUT_LIMIT};
use crate::link_choice;
use crate::messages::{self, Meaning, Run};
use crate::pack::{Pack, blocking};
use crate::shims;
use crate::types::{EngineMode, Operation, Resolved};

pub struct Fallback {
    pub launcher: Launcher,
    pub pack: Pack,
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Found {
    pub shows: Vec<SourceShow>,
    /// With a single result the script goes on to its episodes.
    pub episodes: Option<Vec<EpisodeNumber>>,
}

/// The place of a show in the results of a search.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    pub query: &'a str,
    pub index: u32,
    /// Empty when it is not known.
    pub title: &'a str,
    /// The show that has to be there. None when any will do.
    pub id: Option<AnilistId>,
}

/// A run that ended, with what it left in its folder.
struct Ended {
    code: Option<i32>,
    stdout: String,
    stderr: String,
    capture: Option<String>,
    history: Option<String>,
    selected: bool,
    mode: Mode,
    /// What the script searched for, which it may repeat in what it says.
    query: String,
}

/// The query as the script may get it. It looks for options in every argument, so one that
/// starts with a hyphen could start its updater or a download.
pub fn bare_query(query: &str) -> &str {
    query
        .trim_start_matches(|c: char| c == '-' || c.is_whitespace())
        .trim_end()
}

impl Fallback {
    pub async fn search(
        &self,
        query: &str,
        mode: Mode,
        cancel: &CancellationToken,
    ) -> Result<Found, EngineError> {
        let query = bare_query(query);
        if query.is_empty() {
            return Ok(Found::default());
        }
        let ended = self
            .run(Operation::Search, query, Vec::new(), mode, cancel)
            .await?;

        let show = |index: u32, title: &str| SourceShow {
            source_ref: SourceRef {
                provider: self.pack.info.provider.clone(),
                kind: SourceRefKind::Fallback {
                    query: query.into(),
                    index,
                    title: title.into(),
                },
            },
            title: if title.is_empty() { query } else { title }.into(),
            anilist_id: None,
            local_id: None,
            mal_id: None,
        };
        let only = |episodes| Found {
            shows: vec![show(1, "")],
            episodes,
        };

        match ended.meaning() {
            Some(Meaning::Empty) => return Ok(Found::default()),
            // With a single result the script goes on, and stops at that show's problem.
            Some(Meaning::Error(EngineError::NoEpisodes)) => return Ok(only(Some(Vec::new()))),
            Some(Meaning::Error(
                EngineError::NoSources { .. }
                | EngineError::NoValidSources
                | EngineError::EpisodeNotReleased,
            )) => return Ok(only(None)),
            Some(Meaning::Error(error)) => return Err(error),
            Some(Meaning::ListCaptured) | None => {}
        }
        match ended.captured()? {
            Some(Captured::Shows(shows)) => Ok(Found {
                shows: shows
                    .iter()
                    .map(|(index, title)| show(*index, title))
                    .collect(),
                episodes: None,
            }),
            Some(Captured::Episodes(episodes)) => Ok(only(Some(episodes))),
            // A single show with a single episode, which the script has resolved. Links are
            // never kept, but the history now tells what the show is.
            None => {
                ended.links()?;
                let Some(played) = ended.last_played() else {
                    return Ok(only(None));
                };
                let mut show = show(1, &played.title);
                show.anilist_id = played.anilist_id;
                Ok(Found {
                    shows: vec![show],
                    episodes: Some(vec![played.episode]),
                })
            }
        }
    }

    pub async fn episodes(
        &self,
        place: Place<'_>,
        mode: Mode,
        cancel: &CancellationToken,
    ) -> Result<Vec<EpisodeNumber>, BridgeFailure> {
        let ended = self
            .run(
                Operation::Episodes,
                place.query,
                select(place.index),
                mode,
                cancel,
            )
            .await?;
        if let Some(Meaning::Error(error)) = ended.meaning() {
            return Err(error.into());
        }
        match ended.captured()? {
            Some(Captured::Episodes(episodes)) => Ok(episodes),
            Some(Captured::Shows(_)) => Err(ended.wrong_menu().into()),
            None => {
                ended.links()?;
                match ended.played_at(place)? {
                    Some(played) => Ok(vec![played.episode]),
                    None => Err(EngineError::ParseFailed {
                        detail: "no list of episodes and no history".into(),
                    }
                    .into()),
                }
            }
        }
    }

    pub async fn resolve(
        &self,
        place: Place<'_>,
        episode: &EpisodeNumber,
        mode: Mode,
        cancel: &CancellationToken,
    ) -> Result<Resolved, BridgeFailure> {
        if !parser::is_episode(&episode.0) {
            return Err(EngineError::InvalidEpisode.into());
        }
        let mut options = select(place.index);
        options.extend([Arg::plain("-e"), Arg::plain(&episode.0)]);
        let ended = self
            .run(Operation::Resolve, place.query, options, mode, cancel)
            .await?;
        if let Some(Meaning::Error(error)) = ended.meaning() {
            return Err(error.into());
        }
        if ended.capture.is_some() {
            return Err(ended.wrong_menu().into());
        }
        let mut links = ended.links()?;
        link_choice::sort(&mut links);
        let played = ended.played_at(place)?;
        Ok(Resolved {
            links,
            anilist_id: played.as_ref().and_then(|played| played.anilist_id),
            title: played.map(|played| played.title),
        })
    }

    async fn run(
        &self,
        operation: Operation,
        query: &str,
        options: Vec<Arg>,
        mode: Mode,
        cancel: &CancellationToken,
    ) -> Result<Ended, EngineError> {
        let query = bare_query(query);
        if query.is_empty() {
            return Err(EngineError::internal(&"a stored search without a query"));
        }
        let selected = !options.is_empty();
        let mut args = options;
        // Also for a list: with a single episode the script goes on and resolves it.
        if mode == Mode::Dub {
            args.push(Arg::plain("--dub"));
        }
        args.push(Arg::Query(query.into()));

        let folder = RunFolder::new(&self.launcher.env.scratch).await?;
        let launcher = Launcher {
            env: EngineEnv {
                scratch: folder.path().to_owned(),
                ..self.launcher.env.clone()
            },
            ..self.launcher.clone()
        };
        let capture = folder.path().join("capture");
        let shims = folder.shims();
        let launch = Launch {
            operation,
            mode: EngineMode::Fallback,
            script: self.pack.script(),
            args,
            capture: Some(Capture {
                shims: &shims,
                file: &capture,
            }),
        };
        let output = launcher.run(&self.pack, launch, cancel).await?;
        let (capture, history) = folder.finish(capture).await?;
        Ok(Ended {
            code: output.code,
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            capture,
            history,
            selected,
            mode,
            query: query.into(),
        })
    }
}

fn select(index: u32) -> Vec<Arg> {
    vec![Arg::plain("-S"), Arg::plain(index.to_string())]
}

/// Both come from the same script, but only the captured one went through a menu.
pub(crate) fn same_title(one: &str, other: &str) -> bool {
    one.split_whitespace().eq(other.split_whitespace())
}

impl Ended {
    /// None for a run that succeeded: a message is no failure then.
    fn meaning(&self) -> Option<Meaning> {
        if self.code == Some(0) {
            return None;
        }
        let run = Run {
            mode: self.mode,
            selected: self.selected,
            captured: self.capture.is_some(),
        };
        match messages::known_message(&self.stderr, run)? {
            Meaning::Error(error) => Some(Meaning::Error(error.without_query(&self.query))),
            other => Some(other),
        }
    }

    fn captured(&self) -> Result<Option<Captured>, EngineError> {
        self.capture.as_deref().map(parser::captured).transpose()
    }

    /// The links of a run that was expected to end with them.
    fn links(&self) -> Result<Vec<moonreel_common::ids::StreamLink>, EngineError> {
        let unknown =
            || messages::unknown_failure(&self.stderr, self.code).without_query(&self.query);
        if self.code != Some(0) {
            return Err(unknown());
        }
        parser::links(&self.stdout)?.ok_or_else(unknown)
    }

    fn last_played(&self) -> Option<HistoryLine> {
        self.history.as_deref().and_then(parser::last_played)
    }

    /// The same, checked against the show that was wanted.
    fn played_at(&self, place: Place<'_>) -> Result<Option<HistoryLine>, BridgeFailure> {
        let Some(played) = self.last_played() else {
            return Ok(None);
        };
        let other_title = !place.title.is_empty() && !same_title(&played.title, place.title);
        let both_known = place.id.is_some() && played.anilist_id.is_some();
        if other_title || (both_known && played.anilist_id != place.id) {
            return Err(BridgeFailure::AnotherShow {
                anilist_id: played.anilist_id,
                title: played.title,
            });
        }
        Ok(Some(played))
    }

    fn wrong_menu(&self) -> EngineError {
        EngineError::ParseFailed {
            detail: "the script opened a menu that was not expected".into(),
        }
    }
}

/// The folder of one run. Two resolves may run at once, and a shared history or capture file
/// would mix them up.
struct RunFolder(TempDir);

impl RunFolder {
    async fn new(scratch: &Path) -> Result<Self, EngineError> {
        let scratch = scratch.to_owned();
        blocking(move || {
            // Each time, because the user may empty the cache while Moonreel runs.
            std::fs::create_dir_all(&scratch)
                .and_then(|()| tempfile::Builder::new().prefix("run-").tempdir_in(&scratch))
                .map(Self)
                .and_then(|folder| shims::write(&folder.shims()).map(|()| folder))
                .map_err(|error| EngineError::internal(&format!("scratch folder: {error}")))
        })
        .await
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn shims(&self) -> PathBuf {
        self.0.path().join("menu")
    }

    /// Reads the capture and the history file, then removes the folder.
    async fn finish(
        self,
        capture: PathBuf,
    ) -> Result<(Option<String>, Option<String>), EngineError> {
        blocking(move || {
            let history = self.0.path().join("ani-hsts");
            let files = (read(&capture)?, read(&history)?);
            if let Err(error) = self.0.close() {
                tracing::warn!(%error, "a scratch folder could not be removed");
            }
            Ok(files)
        })
        .await
    }
}

/// None when there is no such file. The limit is the one for the script's output.
fn read(path: &Path) -> Result<Option<String>, EngineError> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(EngineError::internal(&error)),
    };
    let mut bytes = Vec::new();
    file.take(OUTPUT_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| EngineError::internal(&error))?;
    if bytes.len() > OUTPUT_LIMIT {
        return Err(EngineError::ParseFailed {
            detail: format!("more than {OUTPUT_LIMIT} bytes in a file of the script"),
        });
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}
