// SPDX-License-Identifier: GPL-3.0-or-later
//! When the window goes and when the app ends (docs/02-screens-and-flows.md, Window and OS
//! behaviour).

use std::sync::atomic::{AtomicBool, Ordering};

use moonreel_player::{Player, PlayerSnapshot};
use tauri::{AppHandle, Manager, Window, WindowEvent};
use tokio::sync::watch;

use crate::state::AppState;

/// Whether the app goes on without its window, for the sake of a player.
#[derive(Default)]
pub struct Background(AtomicBool);

impl Background {
    /// True when the closed window has to stay, hidden. Marked before the session is looked at:
    /// one that ends in between is then seen here or by [`Self::until_over`].
    pub fn enter(&self, session: &watch::Receiver<Option<PlayerSnapshot>>) -> bool {
        self.0.store(true, Ordering::SeqCst);
        let goes_on = goes_on(&session.borrow());
        if !goes_on {
            self.leave();
        }
        goes_on
    }

    /// The window is hidden because it was closed.
    pub fn is_on(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    /// The window is there again.
    pub fn leave(&self) {
        self.0.store(false, Ordering::SeqCst);
    }

    /// Returns when a session ends while there is no window.
    pub async fn until_over(&self, mut session: watch::Receiver<Option<PlayerSnapshot>>) {
        while session.changed().await.is_ok() {
            let goes_on = goes_on(&session.borrow_and_update());
            if !goes_on && self.is_on() {
                return;
            }
        }
        // The player is gone, so the app is ending already.
        std::future::pending().await
    }
}

fn goes_on(snapshot: &Option<PlayerSnapshot>) -> bool {
    snapshot
        .as_ref()
        .is_some_and(PlayerSnapshot::outlives_the_window)
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let state = window.state::<AppState>();
    let Ok(player) = state.player() else {
        return;
    };
    if state.background.enter(&player.snapshots()) {
        api.prevent_close();
        // Fails only if the window is already gone.
        let _ = window.hide();
        tracing::info!("the window is closed, and the player goes on");
    }
}

/// Ends the app after a session that has outlived the window.
pub fn end_with_the_session(app: &AppHandle, player: &Player) {
    let (app, session) = (app.clone(), player.snapshots());
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        state.background.until_over(session).await;
        tracing::info!("the session is over and the window is closed");
        app.exit(0);
    });
}

/// Registers for the signals by which a system asks the app to end, and gives the name of the
/// first that comes. Without a handler each of them kills the process, and nothing is shut down.
#[cfg(unix)]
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
    #[cfg(unix)]
    {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            match end_signal() {
                Ok(told) => {
                    let name = told.await;
                    tracing::info!(name, "the system asks the app to end");
                    app.exit(0);
                }
                Err(error) => tracing::warn!(%error, "a signal would end the app at once"),
            }
        });
    }
    #[cfg(not(unix))]
    let _ = app;
}

/// For a second start of the app.
pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        // The first start may still be at work.
        if let Some(state) = app.try_state::<AppState>() {
            state.background.leave();
        }
        // Each fails only if the window is already gone.
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
#[path = "lifecycle_test.rs"]
mod lifecycle_test;
