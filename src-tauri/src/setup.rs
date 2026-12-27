// SPDX-License-Identifier: GPL-3.0-or-later
//! Joins the installations of `crates/tools` to the engine and to the page.

use std::sync::Arc;

use moonreel_engine::service::EngineService;
use moonreel_tools::setup::{Setup, SetupProgresses};
use tauri::{AppHandle, Emitter};

use crate::events::SETUP_PROGRESS_EVENT;

/// The engine says in its status which programs it uses.
pub fn tell_the_engine(setup: &Setup, engine: Arc<EngineService>) {
    let mut changed = setup.changed();
    tauri::async_runtime::spawn(async move {
        while changed.changed().await.is_ok() {
            engine.tools_changed().await;
        }
    });
}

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
