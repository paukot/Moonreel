// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_common::ids::{EpisodeNumber, Mode, SourceShow};
use moonreel_engine::{
    Engine, EngineHealth, EngineMode, EngineStatus, Operation, SearchOpts, StartedBy, StepOutcome,
    WantedShow,
};
use moonreel_updates::{Asked, EnginePacks};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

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

/// Only ever for a search the user has typed.
pub async fn search(
    state: &AppState,
    query: &str,
    opts: SearchOpts,
) -> Result<Vec<SourceShow>, CommandError> {
    let engine = state.engine()?;
    Ok(StartedBy::User.run(engine.search(query, opts)).await?)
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

pub async fn packs(state: &AppState) -> Result<EnginePacks, CommandError> {
    Ok(state.updates()?.packs().await?)
}

/// Asks for a newer list and does what follows from it.
pub async fn check_updates(state: &AppState) -> Result<EnginePacks, CommandError> {
    state.updates()?.check(Asked::Click).await?;
    packs(state).await
}

pub async fn install_pack(state: &AppState, id: &str) -> Result<EnginePacks, CommandError> {
    state.updates()?.install(id).await?;
    packs(state).await
}

pub async fn use_pack(state: &AppState, id: Option<&str>) -> Result<EnginePacks, CommandError> {
    state.updates()?.use_pack(id).await?;
    packs(state).await
}

pub async fn remove_pack(state: &AppState, id: &str) -> Result<EnginePacks, CommandError> {
    state.updates()?.remove(id).await?;
    packs(state).await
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
    by_user: Option<bool>,
) -> Result<Vec<EpisodeNumber>, CommandError> {
    let by = match by_user {
        Some(true) => StartedBy::User,
        _ => StartedBy::Moonreel,
    };
    let found = episodes(&state, show, mode, refresh.unwrap_or(false));
    guarded(by.run(found)).await
}

/// Contacts the source. Only ever on the user's click.
#[tauri::command]
pub async fn engine_self_test(state: State<'_, AppState>) -> Result<SelfTest, CommandError> {
    guarded(self_test(&state)).await
}

#[tauri::command]
pub async fn engine_packs(state: State<'_, AppState>) -> Result<EnginePacks, CommandError> {
    guarded(packs(&state)).await
}

/// May test a new pack at the source. Only ever on the user's click.
#[tauri::command]
pub async fn engine_check_updates(state: State<'_, AppState>) -> Result<EnginePacks, CommandError> {
    guarded(check_updates(&state)).await
}

/// Tests the pack at the source. Only ever on the user's click.
#[tauri::command]
pub async fn engine_install_pack(
    state: State<'_, AppState>,
    id: String,
) -> Result<EnginePacks, CommandError> {
    guarded(install_pack(&state, &id)).await
}

/// Null takes the pin away, and may then test the newest pack at the source.
#[tauri::command]
pub async fn engine_use_pack(
    state: State<'_, AppState>,
    id: Option<String>,
) -> Result<EnginePacks, CommandError> {
    guarded(use_pack(&state, id.as_deref())).await
}

#[tauri::command]
pub async fn engine_remove_pack(
    state: State<'_, AppState>,
    id: String,
) -> Result<EnginePacks, CommandError> {
    guarded(remove_pack(&state, &id)).await
}
