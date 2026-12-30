// SPDX-License-Identifier: GPL-3.0-or-later

//! Sums over what was watched here.

use moonreel_catalog::StatsOverview;
use moonreel_common::error::CommandError;
use moonreel_storage::StatsRange;
use tauri::State;

use crate::error::guarded;
use crate::state::AppState;

#[tauri::command]
pub async fn stats_overview(
    state: State<'_, AppState>,
    range: StatsRange,
) -> Result<StatsOverview, CommandError> {
    guarded(async { Ok(state.catalog()?.stats(range).await?) }).await
}
