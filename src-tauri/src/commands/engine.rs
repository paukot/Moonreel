// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_common::ids::{EpisodeNumber, Mode, SourceShow};
use moonreel_engine::{
    Engine, EngineHealth, EngineMode, EngineStatus, Operation, SearchOpts, StepOutcome, WantedShow,
};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::commands::history::remember_search;
use crate::error::guarded;
use crate::state::AppState;

/// What `engine_self_test` answers: the steps that ran, in order. A failed step is the last.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SelfTest {
    /// Null without a pack.
    mode: Option<EngineMode>,
    steps: Vec<SelfTestStep>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SelfTestStep {
    operation: Operation,
    duration_ms: u64,
    /// Absent when the step passed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    error: Option<CommandError>,
}

impl From<EngineHealth> for SelfTest {
    fn from(health: EngineHealth) -> Self {
        let step = |step: moonreel_engine::HealthStep| SelfTestStep {
            operation: step.operation,
            duration_ms: u64::try_from(step.took.as_millis()).unwrap_or(u64::MAX),
            error: match step.outcome {
                StepOutcome::Passed => None,
                StepOutcome::Failed(error) => Some(error.into()),
            },
        };
        Self {
            mode: health.mode,
            steps: health.steps.into_iter().map(step).collect(),
        }
    }
}

pub async fn search(
    state: &AppState,
    query: &str,
    opts: SearchOpts,
) -> Result<Vec<SourceShow>, CommandError> {
    let engine = state.engine()?;
    remember_search(state, query).await;
    Ok(engine.search(query, opts).await?)
}

pub async fn episodes(
    state: &AppState,
    show: WantedShow,
    mode: Mode,
    refresh: bool,
) -> Result<Vec<EpisodeNumber>, CommandError> {
    let engine = state.engine()?;
    let address = engine.source_ref(show, mode).await?;
    let wanted = show.anilist_id();
    Ok(if refresh {
        engine.refresh_episodes(wanted, &address, mode).await?
    } else {
        engine.episodes(wanted, &address, mode).await?
    })
}

pub async fn self_test(state: &AppState) -> Result<SelfTest, CommandError> {
    Ok(state.engine()?.self_test().await.into())
}

#[tauri::command]
pub async fn engine_status(state: State<'_, AppState>) -> Result<EngineStatus, CommandError> {
    guarded(async { Ok(state.engine_status()) }).await
}

#[tauri::command]
pub async fn engine_search(
    state: State<'_, AppState>,
    query: String,
    opts: SearchOpts,
) -> Result<Vec<SourceShow>, CommandError> {
    guarded(search(&state, &query, opts)).await
}

#[tauri::command]
pub async fn engine_episodes(
    state: State<'_, AppState>,
    show: WantedShow,
    mode: Mode,
    refresh: Option<bool>,
) -> Result<Vec<EpisodeNumber>, CommandError> {
    guarded(episodes(&state, show, mode, refresh.unwrap_or(false))).await
}

/// Contacts the source. Only ever on the user's click.
#[tauri::command]
pub async fn engine_self_test(state: State<'_, AppState>) -> Result<SelfTest, CommandError> {
    guarded(self_test(&state)).await
}
