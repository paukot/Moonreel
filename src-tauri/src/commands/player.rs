// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_common::ids::AnilistId;
use moonreel_player::{BackendInfo, PlaybackRequest, PlayerCommand, PlayerSnapshot};
use moonreel_storage::ShowPlayback;
use tauri::{State, WebviewWindow};

use crate::dialog;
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
    guarded(async { Ok(state.player()?.snapshot()) }).await
}

#[tauri::command]
pub async fn player_list_backends(
    state: State<'_, AppState>,
) -> Result<Vec<BackendInfo>, CommandError> {
    guarded(async { Ok(state.player()?.backends().await) }).await
}

/// How the user plays the show. Null while nothing was chosen for it.
#[tauri::command]
pub async fn player_show_playback(
    state: State<'_, AppState>,
    anilist_id: AnilistId,
) -> Result<Option<ShowPlayback>, CommandError> {
    guarded(async { Ok(state.database()?.show_playback(anilist_id).await?) }).await
}

/// From here on the settings decide again how the show is played.
#[tauri::command]
pub async fn player_forget_playback(
    state: State<'_, AppState>,
    anilist_id: AnilistId,
) -> Result<(), CommandError> {
    guarded(async {
        // First, so that a session does not keep it anew.
        state.player()?.playback_forgotten(anilist_id);
        Ok(state.database()?.delete_show_playback(anilist_id).await?)
    })
    .await
}

/// Opens a native subtitle file picker and loads the chosen file into the active player (G41).
#[tauri::command]
pub async fn player_pick_subtitle(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    guarded(async {
        let Some(chosen) = dialog::open_subtitle(&window).await? else {
            return Ok(false);
        };
        let path_str = chosen.to_string_lossy().into_owned();
        state
            .player()?
            .command(PlayerCommand::AddSubtitleFile(path_str));
        Ok(true)
    })
    .await
}
