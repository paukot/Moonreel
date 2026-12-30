// SPDX-License-Identifier: GPL-3.0-or-later

//! The process that draws the page: how much it keeps in memory, and what is done when it dies.
//! It can die on its own (docs/10-errors-and-recovery.md, Crashes). The page is then loaded
//! again: what it shows is in the host.

use std::time::{Duration, Instant};

const TOO_SOON: Duration = Duration::from_secs(30);

/// Whether to load the page again after a death at `now`. One that dies again at once would be
/// loaded for ever.
fn load_again(last_death: Option<Instant>, now: Instant) -> bool {
    last_death.is_none_or(|last| now.duration_since(last) >= TOO_SOON)
}

pub fn watch(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    use tauri::Manager;
    use webkit2gtk::WebViewExt;

    use crate::background::Input;
    use crate::lifecycle;

    let app = window.app_handle().clone();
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
        // Without this line in the log, a dead page stays dead.
        tracing::info!("the page's process is watched");
    })
}

/// The page keeps only a moderate number of the pictures it no longer shows. A web browser's
/// share, which is the default, lets a long scroll through the library fill hundreds of
/// megabytes, and here a picture that is needed again comes from this computer.
pub fn keep_few_pictures(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    use webkit2gtk::{CacheModel, WebContextExt, WebViewExt};

    window.with_webview(|webview| {
        if let Some(context) = webview.inner().context() {
            context.set_cache_model(CacheModel::DocumentBrowser);
        }
    })
}

#[cfg(test)]
#[path = "web_process_test.rs"]
mod web_process_test;
