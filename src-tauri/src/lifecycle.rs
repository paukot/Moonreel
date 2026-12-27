// SPDX-License-Identifier: GPL-3.0-or-later
//! When the window goes and when the app ends (docs/02-screens-and-flows.md, Window and OS
//! behaviour). The rules are [`Background`]'s; here they meet the window and the modules.

use moonreel_common::error::CommandError;
use moonreel_downloads::{DownloadCommand, DownloadTarget};
use moonreel_player::{Player, PlayerSnapshot};
use moonreel_storage::settings::CloseAction;
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent};
use tokio::sync::watch;

use crate::background::{Background, CloseChoice, CloseRequest, Input, Step};
use crate::events::{CLOSE_REQUESTED_EVENT, Destination, NAVIGATE_EVENT};
use crate::notification;
use crate::restart::ThisProgram;
use crate::state::AppState;
use crate::tray;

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
    state.update_awake();
    tray::redraw(app);
}

/// Holds the computer awake while the downloads ask for it.
pub fn stay_awake(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    {
        let wanted = app.state::<AppState>().awake();
        let app = app.clone();
        tauri::async_runtime::spawn(crate::inhibit::keep_awake(
            wanted,
            || async {
                let system = zbus::Connection::system().await.ok();
                (system, zbus::Connection::session().await.ok())
            },
            move || {
                let store = app.state::<AppState>();
                let store = store.settings_store().ok();
                let text = store.and_then(|store| {
                    let texts = &store.internal().host_strings;
                    texts.get("host.sleep.reason").cloned()
                });
                text.unwrap_or_default()
            },
        ));
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
}

/// The tray's "Pause all" and "Resume all".
fn command_all(app: &AppHandle, command: DownloadCommand) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if let Ok(downloads) = state.downloads()
            && let Err(error) = downloads.command(DownloadTarget::All, command).await
        {
            tracing::warn!(%error, "the tray could not change the queue");
        }
    });
}

/// Each call on the window fails only if it is gone already, and an event that cannot be sent
/// has no page to reach.
fn take(app: &AppHandle, state: &AppState, step: Step) {
    let window = app.get_webview_window("main");
    match step {
        Step::Page(request) => {
            if request == CloseRequest::NoTray
                && let Some(window) = window
            {
                let _ = window.minimize();
            }
            let _ = app.emit(CLOSE_REQUESTED_EVENT, request);
        }
        Step::Raise => {
            if let Some(window) = window {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }
        Step::Hide => {
            tracing::info!("the window is closed, and Moonreel goes on");
            if let Some(window) = window {
                let _ = window.hide();
            }
        }
        Step::Hold => {
            if let Ok(downloads) = state.downloads() {
                downloads.hold();
            }
        }
        Step::Release => {
            if let Ok(downloads) = state.downloads() {
                downloads.release();
            }
        }
        Step::PauseAll => command_all(app, DownloadCommand::Pause),
        Step::ResumeAll => command_all(app, DownloadCommand::Resume),
        Step::Notify(notice, number) => notification::show(app, notice, number),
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

/// The session is looked at in the same step as the window is closed: what changes from then on
/// reaches a [`Background`] that has closed it.
fn close_window(
    background: &mut Background,
    session: &watch::Receiver<Option<PlayerSnapshot>>,
    on_close: CloseAction,
    has_tray: bool,
) -> Vec<Step> {
    let mut steps = background.step(Input::Player(goes_on(&session.borrow())));
    steps.extend(background.step(Input::Close { on_close, has_tray }));
    steps
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let state = window.state::<AppState>();
    // Without the modules there is nothing to go on with, and the window just closes.
    let (Ok(player), Ok(_)) = (state.player(), state.downloads()) else {
        return;
    };
    api.prevent_close();
    let session = player.snapshots();
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        let has_tray = tray::is_there().await;
        let on_close = app.state::<AppState>().settings().downloads_on_close;
        tell(&app, |background| {
            close_window(background, &session, on_close, has_tray)
        });
    });
}

/// What the user has answered to the question about running downloads.
pub async fn answer(app: &AppHandle, choice: CloseChoice) {
    let has_tray = tray::is_there().await;
    hear(app, Input::Answer { choice, has_tray });
}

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
                    quit(&app);
                }
                Err(error) => tracing::warn!(%error, "a signal would end the app at once"),
            }
        });
    }
    #[cfg(not(unix))]
    let _ = app;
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

/// For a click in the tray or on a notification about the downloads.
pub fn open_downloads(app: &AppHandle) {
    show_window(app);
    let _ = app.emit(NAVIGATE_EVENT, Destination::Downloads);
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
