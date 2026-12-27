// SPDX-License-Identifier: GPL-3.0-or-later

//! The process that draws the page can die on its own (docs/10-errors-and-recovery.md,
//! Crashes). The page is then loaded again: what it shows is in the host.

use std::time::{Duration, Instant};

const TOO_SOON: Duration = Duration::from_secs(30);

/// Whether to load the page again after a death at `now`. One that dies again at once would be
/// loaded for ever.
fn load_again(last_death: Option<Instant>, now: Instant) -> bool {
    last_death.is_none_or(|last| now.duration_since(last) >= TOO_SOON)
}

/// Windows and macOS are not watched yet.
#[cfg(target_os = "linux")]
pub fn watch(app: &tauri::AppHandle) -> tauri::Result<()> {
    use tauri::Manager;
    use webkit2gtk::WebViewExt;

    use crate::background::Input;
    use crate::lifecycle;

    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    let app = app.clone();
    window.with_webview(move |webview| {
        let last_death = std::cell::Cell::new(None);
        webview
            .inner()
            .connect_web_process_terminated(move |page, reason| {
                // A question on that page went with it.
                lifecycle::hear(&app, Input::PageGone);
                let now = Instant::now();
                if load_again(last_death.replace(Some(now)), now) {
                    tracing::error!(
                        ?reason,
                        "the page's process died, and the page is loaded again"
                    );
                    page.reload();
                } else {
                    tracing::error!(
                        ?reason,
                        "the page's process died again, and the page stays empty"
                    );
                }
            });
    })
}

#[cfg(test)]
#[path = "web_process_test.rs"]
mod web_process_test;
