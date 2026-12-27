// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use moonreel_common::error::CommandError;
pub use moonreel_common::ids::WantedShow;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, SourceRef, SourceShow, StreamLink};
use moonreel_common::pack::{ModeScope, PackOrigin, Verdict};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::EngineError;

/// The engine as the rest of Moonreel sees it.
#[async_trait]
pub trait Engine: Send + Sync {
    /// The address of a show that the page knows by its ID. `ResultShifted` when there is none.
    async fn source_ref(&self, show: WantedShow, mode: Mode) -> Result<SourceRef, EngineError>;
    async fn search(&self, query: &str, opts: SearchOpts) -> Result<Vec<SourceShow>, EngineError>;
    /// `wanted` is the show the address was asked for, here and below. Two shows can have one
    /// address, and only one of them rightly.
    async fn episodes(
        &self,
        wanted: Option<AnilistId>,
        show: &SourceRef,
        mode: Mode,
    ) -> Result<Vec<EpisodeNumber>, EngineError>;
    /// The same without the kept list.
    async fn refresh_episodes(
        &self,
        wanted: Option<AnilistId>,
        show: &SourceRef,
        mode: Mode,
    ) -> Result<Vec<EpisodeNumber>, EngineError>;
    async fn resolve(
        &self,
        wanted: Option<AnilistId>,
        show: &SourceRef,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> Result<Resolved, EngineError>;
    /// Runs the three live steps. It contacts the source.
    async fn self_test(&self) -> EngineHealth;
    fn status(&self) -> EngineStatus;
}

/// What the engine cannot know by itself about shows. The host answers from the catalog.
#[async_trait]
pub trait Shows: Send + Sync {
    /// The titles to search a show by, the most likely one first. Empty when nothing is known.
    async fn titles(&self, show: AnilistId) -> Vec<String>;
    /// The place among the titles of search results of the one that surely is this show.
    async fn find(&self, show: AnilistId, titles: &[String]) -> Option<usize>;
    /// The ID `from` was guessed from a title, and a resolve has named `show` with another one,
    /// `to`. Returns when everything recorded is where it belongs and the address is stored.
    async fn correct(&self, from: AnilistId, to: AnilistId, show: &SourceShow);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct SearchOpts {
    pub mode: Mode,
    pub exact: bool,
}

/// What resolving an episode gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    /// Best quality first ([`crate::link_choice::sort`]). Never empty, and only addresses of
    /// the web ([`crate::link_choice::only_web`]).
    pub links: Vec<StreamLink>,
    /// The ID the show is known by. A show that had none, or a wrong guess, got it from this
    /// resolve, and is an ordinary one from here on. None when the source did not name it.
    pub anilist_id: Option<AnilistId>,
    /// Only fallback mode learns it here, from the history file.
    pub title: Option<String>,
}

/// How an operation reaches ani-cli. Not [`Mode`], which is sub or dub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum EngineMode {
    Bridge,
    Fallback,
}

/// In the order in which they follow each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    /// The bridge's own check of the script. No network.
    Selftest,
    Search,
    Episodes,
    Resolve,
}

impl Operation {
    /// As `engine_health.op` holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Selftest => "selftest",
            Self::Search => "search",
            Self::Episodes => "episodes",
            Self::Resolve => "resolve",
        }
    }

    /// docs/04-engine-ani-cli.md, Timeouts and limits.
    pub fn timeout(self, mode: EngineMode) -> Duration {
        let seconds = match (self, mode) {
            (Self::Selftest, _) => 5,
            (Self::Search | Self::Episodes, EngineMode::Bridge) => 20,
            (Self::Resolve, EngineMode::Bridge) => 45,
            (Self::Search, EngineMode::Fallback) => 30,
            (Self::Episodes, EngineMode::Fallback) => 40,
            (Self::Resolve, EngineMode::Fallback) => 75,
        };
        Duration::from_secs(seconds)
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, TS)]
#[ts(export)]
pub struct EngineStatus {
    /// None without a pack.
    pub pack: Option<String>,
    pub ani_cli_version: Option<String>,
    pub origin: Option<PackOrigin>,
    pub mode: Option<EngineMode>,
    /// Why it runs in fallback mode. None in bridge mode.
    pub limited_by: Option<LimitedBy>,
    /// Why there is no pack.
    pub problem: Option<CommandError>,
    /// None when the pack has never asked the source.
    pub last_use: Option<LastUse>,
    pub mode_scope: ModeScope,
    pub shell: Option<PathBuf>,
    pub curl: Option<PathBuf>,
    /// The one the script passes to curl.
    pub user_agent: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum LimitedBy {
    /// The pack has none, as every untested one.
    NoBridge,
    /// The bridge does not fit the script.
    Mismatch,
    /// This run was told so (docs/15-testing.md, End-to-end).
    Forced,
}

/// How the last operation of a pack ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LastUse {
    pub at: i64,
    /// The error code. None when it worked.
    pub code: Option<String>,
}

/// The result of [`Engine::self_test`]: the steps that ran, in order. A failed step is the
/// last one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineHealth {
    pub mode: Option<EngineMode>,
    pub steps: Vec<HealthStep>,
}

impl EngineHealth {
    /// What the test says about the pack. Only an answer of the source that the pack could not
    /// use speaks against it.
    pub fn verdict(&self) -> Verdict {
        match self
            .steps
            .last()
            .map(|step| (step.operation, &step.outcome))
        {
            Some((Operation::Resolve, StepOutcome::Passed)) => Verdict::Passed,
            Some((_, StepOutcome::Failed(error))) if error.is_outage() => Verdict::Unclear,
            Some((
                _,
                StepOutcome::Failed(
                    EngineError::ParseFailed { .. }
                    | EngineError::NoValidSources
                    | EngineError::UpstreamFailed { .. }
                    | EngineError::HttpStatus { .. }
                    | EngineError::NoSources { .. }
                    | EngineError::NoEpisodes
                    | EngineError::ResultShifted,
                ),
            )) => Verdict::Failed,
            _ => Verdict::Unclear,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthStep {
    pub operation: Operation,
    pub outcome: StepOutcome,
    pub took: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOutcome {
    Passed,
    Failed(EngineError),
}
