// SPDX-License-Identifier: GPL-3.0-or-later

//! The tray icon (G16), there while Moonreel goes on without its window for its downloads. It
//! draws what [`crate::background`] says, in the words the page has sent.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::background::{Input, TrayView};
use crate::lifecycle;
use crate::state::AppState;

const ICON: &str = "downloads";
const OPEN: &str = "tray.open";
const TOGGLE: &str = "tray.toggle";
const QUIT: &str = "tray.quit";

/// The icon that is up, if one is.
#[derive(Default)]
pub struct Tray(Mutex<Option<Shown>>);

struct Shown {
    view: TrayView,
    line: MenuItem<Wry>,
    toggle: MenuItem<Wry>,
}

fn word(texts: &BTreeMap<String, String>, key: &str) -> String {
    texts.get(key).cloned().unwrap_or_default()
}

/// How far the downloads are, or that they wait. The page leaves `{{…}}` for the host.
fn line(texts: &BTreeMap<String, String>, view: TrayView) -> String {
    if view.over {
        return word(texts, "host.notify.done_title");
    }
    if view.paused {
        return word(texts, "host.tray.paused");
    }
    let progress = view.progress;
    word(texts, "host.tray.progress")
        .replace("{{done}}", &progress.done.to_string())
        .replace("{{total}}", &progress.total.to_string())
        .replace("{{percent}}", &progress.percent.to_string())
}

fn toggle_word(texts: &BTreeMap<String, String>, view: TrayView) -> String {
    let key = if view.paused && !view.over {
        "host.tray.resume_all"
    } else {
        "host.tray.pause_all"
    };
    word(texts, key)
}

impl Tray {
    fn draw(
        &self,
        app: &AppHandle,
        texts: &BTreeMap<String, String>,
        view: Option<TrayView>,
    ) -> tauri::Result<()> {
        // Only the main thread comes here, so nothing waits for it.
        let mut up = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(view) = view else {
            if up.take().is_some() {
                app.remove_tray_by_id(ICON);
            }
            return Ok(());
        };
        let text = line(texts, view);
        if let Some(shown) = up.as_mut() {
            if shown.view != view {
                shown.line.set_text(&text)?;
                shown.toggle.set_enabled(!view.over)?;
                shown.toggle.set_text(toggle_word(texts, view))?;
                if let Some(icon) = app.tray_by_id(ICON) {
                    icon.set_tooltip(Some(&text))?;
                }
                shown.view = view;
            }
            return Ok(());
        }
        let open = MenuItem::with_id(app, OPEN, word(texts, "host.tray.open"), true, None::<&str>)?;
        let line = MenuItem::new(app, &text, false, None::<&str>)?;
        let toggle = MenuItem::with_id(
            app,
            TOGGLE,
            toggle_word(texts, view),
            !view.over,
            None::<&str>,
        )?;
        let quit = MenuItem::with_id(app, QUIT, word(texts, "host.tray.quit"), true, None::<&str>)?;
        let menu = Menu::with_items(
            app,
            &[
                &open,
                &PredefinedMenuItem::separator(app)?,
                &line,
                &toggle,
                &PredefinedMenuItem::separator(app)?,
                &quit,
            ],
        )?;
        let name = app.package_info().name.clone();
        let mut icon = TrayIconBuilder::with_id(ICON)
            .title(name)
            .tooltip(&text)
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_tray_icon_event(|icon, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    lifecycle::open_downloads(icon.app_handle());
                }
            });
        if let Some(image) = app.default_window_icon() {
            icon = icon.icon(image.clone());
        }
        icon.build(app)?;
        *up = Some(Shown { view, line, toggle });
        Ok(())
    }
}

/// Makes the icon show what it should by now, or takes it away. It draws on the main thread,
/// one change after the other.
pub fn redraw(app: &AppHandle) {
    let handle = app.clone();
    // Fails only when the app ends, which takes the icon along.
    let _ = app.run_on_main_thread(move || {
        let Some(state) = handle.try_state::<AppState>() else {
            return;
        };
        let view = state.background().tray();
        let texts = state
            .settings_store()
            .map(|store| store.internal().host_strings.clone())
            .unwrap_or_default();
        if let Err(error) = state.tray.draw(&handle, &texts, view) {
            tracing::warn!(%error, "the tray icon could not be drawn");
        }
    });
}

/// Registered once for the app: a listener of the builder would stay behind every icon that
/// was taken away.
pub fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        OPEN => lifecycle::open_downloads(app),
        TOGGLE => {
            let view = app.state::<AppState>().background().tray();
            let input = if view.is_some_and(|view| view.paused) {
                Input::TrayResume
            } else {
                Input::TrayPause
            };
            lifecycle::hear(app, input);
        }
        QUIT => lifecycle::quit(app),
        _ => {}
    }
}

/// Whether something on the desktop shows tray icons. One that nobody shows is "created" all
/// the same, so the desktop is asked, at the moment the window would go.
#[cfg(target_os = "linux")]
pub async fn is_there() -> bool {
    /// A desktop that does not answer counts as one without a tray.
    const LONGEST_ANSWER: std::time::Duration = std::time::Duration::from_secs(2);
    let asked = async {
        match zbus::Connection::session().await {
            Ok(bus) => has_host_on(&bus).await,
            Err(_) => false,
        }
    };
    tokio::time::timeout(LONGEST_ANSWER, asked)
        .await
        .unwrap_or(false)
}

#[cfg(not(target_os = "linux"))]
pub async fn is_there() -> bool {
    true
}

#[cfg(target_os = "linux")]
async fn has_host_on(bus: &zbus::Connection) -> bool {
    const WATCHER: &str = "org.kde.StatusNotifierWatcher";
    let answer = bus
        .call_method(
            Some(WATCHER),
            "/StatusNotifierWatcher",
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(WATCHER, "IsStatusNotifierHostRegistered"),
        )
        .await;
    let value = answer.ok().and_then(|reply| {
        reply
            .body()
            .deserialize::<zbus::zvariant::OwnedValue>()
            .ok()
    });
    value.and_then(|value| bool::try_from(value).ok()) == Some(true)
}

#[cfg(test)]
#[path = "tray_test.rs"]
mod tray_test;
