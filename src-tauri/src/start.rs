// SPDX-License-Identifier: GPL-3.0-or-later
//! The last of the start-up order (docs/03): what goes on beside the window, which does not wait
//! for it. Moonreel itself contacts nobody before the notice is accepted, and a queue of downloads
//! waits for the end of the first-run setup (docs/02, First-run setup).

use crate::commands::setup;
use crate::state::AppState;
use crate::updates;

/// `described`: the lists show something else, because AniList has described shows of theirs.
pub fn go_on(state: &AppState, described: impl Fn() + Send + 'static) {
    begin_queue(state);
    if let Ok(files) = state.files() {
        let files = files.clone();
        tauri::async_runtime::spawn(async move { files.rescan_when_due().await });
    }
    if let Ok(updates) = state.updates() {
        updates::begin(updates, state.notice_accepted());
    }
    if let Some(catalog) = state.shared_catalog() {
        let accepted = state.notice_accepted();
        // The task then stays, as the one that asks AniList about the shows that are not
        // described.
        tauri::async_runtime::spawn(async move {
            catalog.tidy().await;
            accepted.await;
            catalog.keep_described(described).await;
        });
    }
}

/// Lets the downloads of an earlier run go on, once the setup is over. With data that cannot be
/// written there is no setup that could end, and the queue goes on as it does without one.
pub fn begin_queue(state: &AppState) {
    if let Ok(downloads) = state.downloads()
        && (setup::record(state).completed || state.storage_error().is_some())
    {
        downloads.begin();
    }
}

#[cfg(test)]
#[path = "start_test.rs"]
mod start_test;
