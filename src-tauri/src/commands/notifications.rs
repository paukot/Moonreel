// SPDX-License-Identifier: GPL-3.0-or-later

//! What the bell lists.

use moonreel_catalog::NotificationItem;
use moonreel_common::error::CommandError;
use tauri::{AppHandle, State};

use crate::error::guarded;
use crate::notifications;
use crate::state::AppState;

#[tauri::command]
pub async fn notifications_list(
    state: State<'_, AppState>,
) -> Result<Vec<NotificationItem>, CommandError> {
    guarded(async { Ok(state.catalog()?.notifications().await?) }).await
}

/// Marks one as read, or without an ID all of them.
#[tauri::command]
pub async fn notifications_mark_read(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Option<i64>,
) -> Result<(), CommandError> {
    guarded(notifications::read(&app, &state, id)).await
}
