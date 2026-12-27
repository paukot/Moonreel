// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Duration;

use moonreel_common::error::CommandError;
use moonreel_common::ids::Mode;
use moonreel_common::redact::hide_words;

/// One variant per code of docs/10-errors-and-recovery.md, engine.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("there is no engine pack")]
    NoPack,
    #[error("pack {pack}: {reason}")]
    PackInvalid { pack: String, reason: String },
    /// The project has withdrawn it, and no other pack is there to run.
    #[error("pack {pack} was withdrawn")]
    PackRevoked { pack: String },
    #[error("there is no shell to run the engine in: {detail}")]
    RuntimeMissing { detail: String },
    #[error("{program} is missing")]
    DependencyMissing { program: String },
    #[error("{detail}")]
    CloudflareBlocked { detail: String },
    #[error("{detail}")]
    Network { detail: String },
    #[error("{detail}")]
    HttpStatus { status: String, detail: String },
    #[error("no answer after {} s", .after.as_secs())]
    Timeout { after: Duration },
    #[error("no episodes are released")]
    NoEpisodes,
    #[error("no sources for {}", mode_name(*.mode))]
    NoSources { mode: Mode },
    #[error("released, but without a valid source")]
    NoValidSources,
    #[error("the episode is not released")]
    EpisodeNotReleased,
    #[error("the episode is not in the list")]
    InvalidEpisode,
    #[error("the search results have changed")]
    ResultShifted,
    #[error("{detail}")]
    ParseFailed { detail: String },
    #[error("{detail}")]
    UpstreamFailed { detail: String },
    #[error("{detail}")]
    Internal { detail: String },
    /// By the caller, or by a newer search. Never shown.
    #[error("cancelled")]
    Cancelled,
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Sub => "sub",
        Mode::Dub => "dub",
    }
}

impl EngineError {
    /// The source is down or has had enough for now, which it would say to any pack.
    pub(crate) fn is_outage(&self) -> bool {
        let Self::HttpStatus { status, .. } = self else {
            return false;
        };
        status.starts_with('5') || matches!(&**status, "408" | "429")
    }

    /// Takes a search out of the script's own words, which the host logs with the error.
    pub fn without_query(mut self, query: &str) -> Self {
        if let Self::RuntimeMissing { detail }
        | Self::CloudflareBlocked { detail }
        | Self::Network { detail }
        | Self::HttpStatus { detail, .. }
        | Self::ParseFailed { detail }
        | Self::UpstreamFailed { detail }
        | Self::Internal { detail } = &mut self
        {
            *detail = hide_words(detail, query, "<query>");
        }
        self
    }

    pub(crate) fn internal(detail: &dyn std::fmt::Display) -> Self {
        Self::Internal {
            detail: detail.to_string(),
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::NoPack => "engine.no_pack",
            Self::PackInvalid { .. } => "engine.pack_invalid",
            Self::PackRevoked { .. } => "engine.pack_revoked",
            Self::RuntimeMissing { .. } => "engine.runtime_missing",
            Self::DependencyMissing { .. } => "engine.dependency_missing",
            Self::CloudflareBlocked { .. } => "engine.cloudflare_blocked",
            Self::Network { .. } => "engine.network",
            Self::HttpStatus { .. } => "engine.http_status",
            Self::Timeout { .. } => "engine.timeout",
            Self::NoEpisodes => "engine.no_episodes",
            Self::NoSources { .. } => "engine.no_sources",
            Self::NoValidSources => "engine.no_valid_sources",
            Self::EpisodeNotReleased => "engine.episode_not_released",
            Self::InvalidEpisode => "engine.invalid_episode",
            Self::ResultShifted => "engine.result_shifted",
            Self::ParseFailed { .. } => "engine.parse_failed",
            Self::UpstreamFailed { .. } => "engine.upstream_failed",
            Self::Internal { .. } => "engine.internal",
            Self::Cancelled => "engine.cancelled",
        }
    }

    /// The rows of the catalogue whose action is Retry.
    fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::CloudflareBlocked { .. }
                | Self::Network { .. }
                | Self::HttpStatus { .. }
                | Self::Timeout { .. }
                | Self::NoValidSources
                | Self::ParseFailed { .. }
                | Self::UpstreamFailed { .. }
        )
    }
}

impl From<EngineError> for CommandError {
    fn from(error: EngineError) -> Self {
        let mut command_error = Self::new(error.code()).with_detail(error.to_string());
        command_error.retryable = error.is_retryable();
        match error {
            EngineError::PackInvalid { pack, .. } | EngineError::PackRevoked { pack } => {
                command_error.with_param("pack", pack)
            }
            EngineError::DependencyMissing { program } => {
                command_error.with_param("program", program)
            }
            EngineError::HttpStatus { status, .. } => command_error.with_param("status", status),
            EngineError::Timeout { after } => {
                command_error.with_param("seconds", after.as_secs().to_string())
            }
            EngineError::NoSources { mode } => command_error.with_param("mode", mode_name(mode)),
            _ => command_error,
        }
    }
}
