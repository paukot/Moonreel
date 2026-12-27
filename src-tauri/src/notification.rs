// SPDX-License-Identifier: GPL-3.0-or-later

//! The notification about downloads that go no further (docs/02-screens-and-flows.md, Window
//! and OS behaviour), in the words the page has sent.

use std::collections::BTreeMap;
use std::time::Duration;

use moonreel_downloads::{Notice, StopReason};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::oneshot;

use crate::background::Input;
use crate::lifecycle;
use crate::state::AppState;

/// How long an app without a window stays for a click on its notification.
const WAIT: Duration = Duration::from_secs(60);

/// The title and the body. The page leaves `{{…}}` for the host.
fn words(texts: &BTreeMap<String, String>, notice: Notice) -> (String, String) {
    let word = |key: &str| {
        let key = format!("host.notify.{key}");
        texts.get(&key).cloned().unwrap_or_default()
    };
    match notice {
        Notice::Done { done, failed } => {
            let body = if failed == 0 {
                "done_body"
            } else {
                "failed_body"
            };
            let body = word(body)
                .replace("{{done}}", &done.to_string())
                .replace("{{failed}}", &failed.to_string());
            (word("done_title"), body)
        }
        Notice::Stopped(reason) => {
            let body = match reason {
                StopReason::DiskFull => "stopped_disk_full",
                StopReason::Failures => "stopped_errors",
                StopReason::Other => "stopped_other",
            };
            (word("stopped_title"), word(body))
        }
    }
}

/// Waits until the notification is closed, or turns out never to have been shown, and no
/// longer than the app stays for it.
async fn over(closed: oneshot::Receiver<()>) {
    let _ = tokio::time::timeout(WAIT, closed).await;
}

/// `shown` tells that the notification is closed, and dropped that there is none.
fn send(app: &AppHandle, state: &AppState, notice: Notice, shown: oneshot::Sender<()>) {
    let texts = state
        .settings_store()
        .map(|store| store.internal().host_strings.clone())
        .unwrap_or_default();
    let (title, body) = words(&texts, notice);
    let builder = app.notification().builder().title(title).body(body);
    #[cfg(all(unix, not(target_os = "macos")))]
    let builder = builder.on_close(move || {
        let _ = shown.send(());
    });
    // Elsewhere nothing says when it closed, so it has its full time.
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    tauri::async_runtime::spawn(async move {
        let mut shown = shown;
        shown.closed().await;
    });
    if let Err(error) = builder.show() {
        tracing::warn!(%error, "the notification could not be shown");
    }
}

/// Shows the notification where they are wanted, then says that the app need not wait for it.
pub fn show(app: &AppHandle, notice: Notice, number: u32) {
    let (shown, closed) = oneshot::channel();
    if let Some(state) = app.try_state::<AppState>()
        && state.settings().notify_download_finished
    {
        send(app, &state, notice, shown);
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        over(closed).await;
        lifecycle::hear(&app, Input::NoticeOver(number));
    });
}

/// A click on a notification brings the window back, on the downloads. Registered once, before
/// the first one is shown: without a listener a notification takes no click.
pub fn on_click(app: &AppHandle) {
    let handle = app.clone();
    let registered = app.notification().on_action(move |action| {
        if action.action_id() == "tap" {
            lifecycle::open_downloads(&handle);
        }
    });
    if let Err(error) = registered {
        tracing::warn!(%error, "a click on a notification would do nothing");
    }
}

#[cfg(test)]
#[path = "notification_test.rs"]
mod notification_test;
