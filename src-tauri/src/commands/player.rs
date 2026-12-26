// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_player::{BackendInfo, PlaybackRequest, PlayerCommand, PlayerSnapshot};
use tauri::State;

use crate::error::guarded;
use crate::state::AppState;

/// Answers with the ID of the session at once. How it goes is told by its snapshots.
#[tauri::command]
pub async fn player_play(
    state: State<'_, AppState>,
    request: PlaybackRequest,
) -> Result<u64, CommandError> {
    guarded(async { Ok(state.player()?.play(request)) }).await
}

#[tauri::command]
pub async fn player_command(
    state: State<'_, AppState>,
    command: PlayerCommand,
) -> Result<(), CommandError> {
    guarded(async {
        state.player()?.command(command);
        Ok(())
    })
    .await
}

/// Null before the first session.
#[tauri::command]
pub async fn player_state(
    state: State<'_, AppState>,
) -> Result<Option<PlayerSnapshot>, CommandError> {
    guarded(async { Ok(state.player()?.snapshots().borrow().clone()) }).await
}

#[tauri::command]
pub async fn player_list_backends(
    state: State<'_, AppState>,
) -> Result<Vec<BackendInfo>, CommandError> {
    guarded(async { Ok(state.player()?.backends().await) }).await
}
