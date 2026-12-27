// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_common::ids::{EpisodeNumber, Mode, SourceShow};
use moonreel_common::pack::Verdict;
use moonreel_engine::{
    Engine, EngineHealth, EngineMode, EngineStatus, Operation, SearchOpts, StartedBy, StepOutcome,
    WantedShow,
};
use moonreel_updates::{Asked, EnginePacks, Fetched, Tested};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::error::guarded;
use crate::state::AppState;

/// What `engine_self_test` answers: the steps that ran, in order. A failed step is the last.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct SelfTest {
    /// The pack that was tested. Another one may be in use by now.
    pack: Option<String>,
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

impl SelfTest {
    fn new(pack: Option<String>, health: EngineHealth) -> Self {
        let step = |step: moonreel_engine::HealthStep| SelfTestStep {
            operation: step.operation,
            duration_ms: u64::try_from(step.took.as_millis()).unwrap_or(u64::MAX),
            error: match step.outcome {
                StepOutcome::Passed => None,
                StepOutcome::Failed(error) => Some(error.into()),
            },
        };
        Self {
            pack,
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
    let engine = state.engine()?;
    let updates = state.updates()?;
    let pack = engine.active_pack();
    let _testing = pack.as_deref().map(|pack| updates.begin_test(pack));
    // Asked for by a click, or by going on to the step of the setup that says it does this.
    let health = StartedBy::User.run(engine.self_test()).await;
    if let Some(pack) = &pack {
        updates.keep_test(pack, health.verdict()).await?;
    }
    Ok(SelfTest::new(pack, health))
}

/// What `engine_accept_untested` answers. The pack is in use only if it passed.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct UntestedResult {
    pub verdict: Verdict,
    /// Null when every step passed.
    pub stopped: Option<UntestedStop>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct UntestedStop {
    operation: String,
    error: CommandError,
}

impl From<Tested> for UntestedResult {
    fn from(tested: Tested) -> Self {
        Self {
            verdict: tested.verdict,
            stopped: tested.stopped.map(|stopped| UntestedStop {
                operation: stopped.step,
                error: stopped.error,
            }),
        }
    }
}

pub async fn fetch_untested(state: &AppState) -> Result<Fetched, CommandError> {
    Ok(state.updates()?.fetch_untested().await?)
}

pub async fn accept_untested(
    state: &AppState,
    sha256: &str,
) -> Result<UntestedResult, CommandError> {
    Ok(state.updates()?.accept_untested(sha256).await?.into())
}

/// Puts the pack of the app back when none runs, and tells why if that does not help.
pub async fn repair(state: &AppState) -> Result<EngineStatus, CommandError> {
    state.updates()?.choose_again().await?;
    let status = state.engine_status();
    match status.problem {
        Some(problem) => Err(problem),
        None => Ok(status),
    }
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

/// Fetches the newest ani-cli and only looks at it. Only ever on the user's click.
#[tauri::command]
pub async fn engine_fetch_untested(state: State<'_, AppState>) -> Result<Fetched, CommandError> {
    guarded(fetch_untested(&state)).await
}

/// Runs an unchecked script and tests it at the source: only ever after the user has agreed to
/// the script with this checksum.
#[tauri::command]
pub async fn engine_accept_untested(
    state: State<'_, AppState>,
    sha256: String,
) -> Result<UntestedResult, CommandError> {
    guarded(accept_untested(&state, &sha256)).await
}

/// Also ends a fetch that is still going on.
#[tauri::command]
pub async fn engine_discard_untested(state: State<'_, AppState>) -> Result<(), CommandError> {
    guarded(async {
        state.updates()?.discard_untested();
        Ok(())
    })
    .await
}

/// Contacts nobody.
#[tauri::command]
pub async fn engine_repair(state: State<'_, AppState>) -> Result<EngineStatus, CommandError> {
    guarded(repair(&state)).await
}
