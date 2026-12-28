// SPDX-License-Identifier: GPL-3.0-or-later
//! When the window goes and when the app ends (docs/02-screens-and-flows.md, Window and OS
//! behaviour). The rules are [`Background`]'s; here they meet the window and the modules.

use moonreel_common::error::CommandError;
use moonreel_player::{Player, PlayerSnapshot};
use tauri::{AppHandle, Manager, Window, WindowEvent};
use tokio::sync::watch;

use crate::background::{Background, CloseChoice, Input, Step};
use crate::restart::ThisProgram;
use crate::state::AppState;

/// Tells [`Background`](crate::background::Background) what has happened, and does what follows.
pub fn hear(app: &AppHandle, input: Input) {
    tell(app, |background| background.step(input));
}

fn tell(app: &AppHandle, news: impl FnOnce(&mut Background) -> Vec<Step>) {
    // The first start may still be at work.
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let steps = news(&mut state.background());
    for step in steps {
        take(app, &state, step);
    }
}

/// Each call on the window fails only if it is gone already.
fn take(app: &AppHandle, state: &AppState, step: Step) {
    let window = app.get_webview_window("main");
    match step {
        Step::Hide => {
            tracing::info!("the window is closed, and Moonreel goes on while the player runs");
            if let Some(window) = window {
                let _ = window.hide();
            }
        }
        Step::Exit => {
            tracing::info!("the window is closed, and nothing keeps Moonreel");
            // Gone at once, however long the end takes.
            if let Some(window) = window {
                let _ = window.hide();
            }
            // Not a quit: the end of the player also comes here when the app is starting again.
            state.end().begin();
            app.exit(0);
        }
    }
}

pub fn goes_on(snapshot: &Option<PlayerSnapshot>) -> bool {
    snapshot
        .as_ref()
        .is_some_and(PlayerSnapshot::outlives_the_window)
}

fn close_window(
    background: &mut Background,
    session: &watch::Receiver<Option<PlayerSnapshot>>,
) -> Vec<Step> {
    let mut steps = background.step(Input::Player(goes_on(&session.borrow())));
    steps.extend(background.step(Input::Close));
    steps
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let state = window.state::<AppState>();
    let Ok(player) = state.player() else {
        return;
    };
    api.prevent_close();
    let session = player.snapshots();
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        tell(&app, |background| close_window(background, &session));
    });
}

/// Kept for IPC compatibility.
pub async fn answer(_app: &AppHandle, _choice: CloseChoice) {}

/// A session that is over may leave nothing to keep the app.
pub fn follow_the_player(app: &AppHandle, player: &Player) {
    let (app, mut session) = (app.clone(), player.snapshots());
    tauri::async_runtime::spawn(async move {
        while session.changed().await.is_ok() {
            let goes_on = goes_on(&session.borrow_and_update());
            hear(&app, Input::Player(goes_on));
        }
    });
}

/// Registers for the signals by which a system asks the app to end, and gives the name of the
/// first that comes. Without a handler each of them kills the process, and nothing is shut down.
fn end_signal() -> std::io::Result<impl Future<Output = &'static str>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate())?;
    let mut hang_up = signal(SignalKind::hangup())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = terminate.recv() => "SIGTERM",
            _ = hang_up.recv() => "SIGHUP",
            _ = interrupt.recv() => "SIGINT",
        }
    })
}

/// Ends the app in order when the system asks it to. Call it once the state is there: the end
/// closes what is in it.
pub fn end_on_signal(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match end_signal() {
            Ok(told) => {
                let name = told.await;
                tracing::info!(name, "the system asks the app to end");
                quit(&app);
            }
            Err(error) => tracing::warn!(%error, "a signal would end the app at once"),
        }
    });
}

/// Before anything is done that needs a restart.
pub fn check_restart(app: &AppHandle) -> Result<(), CommandError> {
    if app.state::<ThisProgram>().can_start() {
        return Ok(());
    }
    Err(CommandError::new("app.cannot_restart"))
}

/// Ends the app for good, also when it was about to start again.
pub fn quit(app: &AppHandle) {
    app.state::<AppState>().end().quit();
    app.exit(0);
}

/// Ends the app as Quit does, and starts it again once everything is closed. False when it is
/// ending already: then the user or the system wants it gone.
pub fn restart(app: &AppHandle) -> bool {
    let begins = app.state::<AppState>().end().restart();
    if begins {
        app.exit(0);
    }
    begins
}

/// For a page that has drawn itself. One that is loaded again behind a closed window does not
/// bring it back.
pub fn page_is_drawn(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.set_page_listens(true);
    let hidden = state.background().is_hidden();
    if let Some(window) = app.get_webview_window("main")
        && !hidden
    {
        // Fails only if the window is already gone.
        let _ = window.show();
    }
}

/// For a second start of the app.
pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        hear(app, Input::Shown);
        // Each fails only if the window is already gone.
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
#[path = "lifecycle_test.rs"]
mod lifecycle_test;
