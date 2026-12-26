// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use moonreel_common::ids::{
    AnilistId, EpisodeNumber, LocalId, Mode, SourceRef, SourceShow, StreamLink,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::EngineError;

/// The engine as the rest of Moonreel sees it.
#[async_trait]
pub trait Engine: Send + Sync {
    /// The address of a show that the page knows by its ID. `ResultShifted` when there is none.
    async fn source_ref(&self, show: WantedShow, mode: Mode) -> Result<SourceRef, EngineError>;
    async fn search(&self, query: &str, opts: SearchOpts) -> Result<Vec<SourceShow>, EngineError>;
    async fn episodes(
        &self,
        show: &SourceRef,
        mode: Mode,
    ) -> Result<Vec<EpisodeNumber>, EngineError>;
    /// The same without the kept list.
    async fn refresh_episodes(
        &self,
        show: &SourceRef,
        mode: Mode,
    ) -> Result<Vec<EpisodeNumber>, EngineError>;
    async fn resolve(
        &self,
        show: &SourceRef,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> Result<Resolved, EngineError>;
    /// Runs the three live steps. It contacts the source.
    async fn self_test(&self) -> EngineHealth;
    fn status(&self) -> EngineStatus;
}

/// A show as the page names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum WantedShow {
    Anilist(AnilistId),
    Local(LocalId),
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
    /// The ID the show is known by. A show that had none got it from this resolve, and is an
    /// ordinary one from here on. None when the source did not name it.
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

/// Where sub or dub makes a difference for a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ModeScope {
    /// Only when resolving.
    Links,
    /// In searches and episode lists too. Always correct, at the cost of extra requests.
    #[default]
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS)]
#[ts(export)]
pub struct EngineStatus {
    /// None without a pack.
    pub pack: Option<String>,
    pub mode: Option<EngineMode>,
    pub mode_scope: ModeScope,
    pub shell: Option<PathBuf>,
    pub curl: Option<PathBuf>,
    /// The one the script passes to curl.
    pub user_agent: Option<String>,
}

/// The result of [`Engine::self_test`]: the steps that ran, in order. A failed step is the
/// last one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineHealth {
    pub mode: Option<EngineMode>,
    pub steps: Vec<HealthStep>,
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
