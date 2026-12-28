// SPDX-License-Identifier: GPL-3.0-or-later
//! Joins tool setup progress from `crates/tools` to the page.

use moonreel_tools::setup::SetupProgresses;
use tauri::{AppHandle, Emitter};

use crate::events::SETUP_PROGRESS_EVENT;

/// `moonreel://setup/progress`. A page that comes later reads the same in `setup_status`.
pub fn forward_events(app: &AppHandle, mut told: SetupProgresses) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(progress) = told.recv().await {
            // An event that cannot be sent has no page to reach.
            let _ = app.emit(SETUP_PROGRESS_EVENT, progress);
        }
    });
}
