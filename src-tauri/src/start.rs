// SPDX-License-Identifier: GPL-3.0-or-later
//! The last of the start-up order (docs/03): what goes on beside the window, which does not wait
//! for it. Moonreel itself contacts nobody before the notice is accepted.

use std::path::PathBuf;
use std::sync::Once;
use std::time::{Duration, Instant};

use moonreel_common::time::unix_now;
use moonreel_library::watcher::{DEFAULT_DEBOUNCE, LibraryWatcher};
use moonreel_storage::{LibraryStatus, TrackerAccountStatus};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::commands::local_library::run_local_scan;
use crate::commands::trackers::sync_tracker_now;
use crate::folders::Folders;
use crate::notifications;
use crate::state::AppState;
use crate::updater;

/// How often the wall clock is read for the end of `debug`: a timer does not count the time the
/// computer slept.
const LOOK_AGAIN: Duration = Duration::from_secs(60);

/// Writes into the log when each step of the start was reached, in milliseconds since the
/// program began. Each once: a page that is loaded again starts nothing.
#[derive(Debug)]
pub struct StartClock {
    began: Instant,
    database: Once,
    answer: Once,
    window: Once,
}

impl StartClock {
    pub fn begin() -> Self {
        Self {
            began: Instant::now(),
            database: Once::new(),
            answer: Once::new(),
            window: Once::new(),
        }
    }

    pub fn database_is_open(&self) {
        self.reached(&self.database, "the database is open");
    }

    /// `app_bootstrap`, which the page asks first.
    pub fn first_command_is_answered(&self) {
        self.reached(&self.answer, "the first command is answered");
    }

    pub fn window_is_shown(&self) {
        self.reached(&self.window, "the window is shown");
    }

    fn reached(&self, step: &Once, what: &str) {
        step.call_once(|| {
            let ms = u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX);
            tracing::info!(ms, "start: {what}");
        });
    }
}

/// `described`: the lists show something else, because AniList has described shows of theirs.
pub fn go_on(state: &AppState, described: impl Fn() + Send + 'static) {
    if let Ok(updater) = state.updater() {
        updater::begin(&updater.service, state.notice_accepted());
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

/// The log level `debug` writes searches and titles, so it goes back to `info` a day after it
/// was chosen, also across restarts (docs/10, Logs).
pub async fn keep_debug_bounded(state: &AppState) {
    let mut look = tokio::time::interval(LOOK_AGAIN);
    loop {
        look.tick().await;
        let Ok(store) = state.settings_store() else {
            return;
        };
        match store.end_debug_if_due(unix_now()).await {
            Ok(true) => state.apply_settings().await,
            Ok(false) => {}
            Err(error) => tracing::warn!(%error, "the log level could not be set back"),
        }
    }
}

/// Starts background local-library and tracker automation:
/// 1. Startup auto-scan (`library.auto_scan_on_startup`)
/// 2. Strictly read-only folder watcher (`library.watch_folders`)
/// 3. Periodic tracker pull (`trackers.pull_interval_min`)
/// 4. New-episode notifier, on the desktop only with `notifications.new_episodes`
pub fn start_automation(app: AppHandle) {
    // 1. Startup auto-scan.
    let scan_app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = scan_app.state::<AppState>();
        if !state.settings().library_auto_scan_on_startup {
            return;
        }
        // When the first-run notice is already accepted, run a single full scan with online
        // matching instead of walking every library root twice back-to-back.
        if state.is_notice_accepted() {
            if let Ok(summary) = run_local_scan(&scan_app, &state, true).await
                && summary.files_added_or_updated > 0
            {
                notify_new_local_files(&scan_app, &state, summary.files_added_or_updated);
            }
            return;
        }
        // First-run: offline disk walk runs right away; AniList matching waits for acceptance.
        let offline = run_local_scan(&scan_app, &state, false).await;
        if let Ok(summary) = offline
            && summary.files_added_or_updated > 0
        {
            notify_new_local_files(&scan_app, &state, summary.files_added_or_updated);
        }
        state.notice_accepted().await;
        if let Ok(summary) = run_local_scan(&scan_app, &state, true).await
            && summary.files_added_or_updated > 0
        {
            notify_new_local_files(&scan_app, &state, summary.files_added_or_updated);
        }
    });

    // 2. Strictly read-only folder watcher.
    let watch_app = app.clone();
    tauri::async_runtime::spawn(async move {
        run_folder_watcher(watch_app).await;
    });

    // 3. Periodic tracker pull.
    let tracker_app = app.clone();
    tauri::async_runtime::spawn(async move {
        run_periodic_tracker_pull(tracker_app).await;
    });

    // 4. Airing episode notifier.
    let notify_app = app;
    tauri::async_runtime::spawn(async move {
        run_airing_notifier(notify_app).await;
    });
}

async fn run_folder_watcher(app: AppHandle) {
    let state = app.state::<AppState>();
    let mut roots_rx = state.roots_changes();
    let initial = enabled_root_paths(&state).await;
    let Ok(Ok((mut watcher, mut trigger_rx))) =
        tokio::task::spawn_blocking(move || LibraryWatcher::start(&initial, DEFAULT_DEBOUNCE))
            .await
    else {
        tracing::warn!("could not start read-only library folder watcher");
        return;
    };

    loop {
        tokio::select! {
            changed = roots_rx.changed() => {
                if changed.is_err() {
                    return;
                }
                let paths = enabled_root_paths(&state).await;
                match tokio::task::spawn_blocking(move || {
                    watcher.set_roots(&paths);
                    watcher
                })
                .await
                {
                    Ok(updated) => watcher = updated,
                    Err(_) => return,
                }
            }
            triggered = trigger_rx.recv() => {
                if triggered.is_none() {
                    return;
                }
                if !state.settings().library_watch_folders {
                    continue;
                }
                let with_lookup = state
                    .settings_store()
                    .is_ok_and(|s| s.internal().notice_accepted_at.is_some());
                if let Ok(summary) = run_local_scan(&app, &state, with_lookup).await
                    && summary.files_added_or_updated > 0
                {
                    notify_new_local_files(&app, &state, summary.files_added_or_updated);
                }
            }
        }
    }
}

async fn enabled_root_paths(state: &AppState) -> Vec<PathBuf> {
    if !state.settings().library_watch_folders {
        return Vec::new();
    }
    let Ok(db) = state.database() else {
        return Vec::new();
    };
    db.library_roots()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.enabled)
        .map(|r| PathBuf::from(r.path))
        .collect()
}

async fn run_periodic_tracker_pull(app: AppHandle) {
    let state = app.state::<AppState>();
    state.notice_accepted().await;
    loop {
        let minutes = u64::from(state.settings().trackers_pull_interval_min.max(15));
        tokio::time::sleep(Duration::from_secs(minutes * 60)).await;
        let Ok(db) = state.database() else {
            continue;
        };
        let Ok(accounts) = db.tracker_accounts_list().await else {
            continue;
        };
        let folders = app.state::<Folders>();
        for account in accounts
            .into_iter()
            .filter(|a| a.status == TrackerAccountStatus::Connected)
        {
            if let Err(err) = sync_tracker_now(&app, &state, &folders, account.tracker).await {
                tracing::warn!(tracker = ?account.tracker, ?err, "periodic tracker sync failed");
            }
        }
    }
}

async fn run_airing_notifier(app: AppHandle) {
    const CHECK_EVERY: Duration = Duration::from_secs(15 * 60);
    let state = app.state::<AppState>();
    state.notice_accepted().await;
    let mut interval = tokio::time::interval(CHECK_EVERY);
    loop {
        interval.tick().await;
        let Ok(db) = state.database() else {
            continue;
        };
        let Ok(watching) = db.library_list(LibraryStatus::Watching).await else {
            continue;
        };
        let now = unix_now();
        for item in watching.entries {
            let Ok(Some(stored)) = db.show(item.anilist_id).await else {
                continue;
            };
            let Some(airing_at) = stored.data.next_airing_at else {
                continue;
            };
            let Some(ep) = stored.data.next_airing_episode else {
                continue;
            };
            // Notify once an episode's scheduled airing time has arrived (within the last 24h).
            if airing_at <= now && now - airing_at <= 86_400 {
                notifications::aired(&app, item.anilist_id, ep).await;
                if !state.settings().notify_new_episodes {
                    continue;
                }
                let ep_key = format!("airing:{ep}");
                if matches!(
                    db.was_episode_notified(item.anilist_id, &ep_key).await,
                    Ok(false)
                ) {
                    let title = stored
                        .data
                        .title_english
                        .or(stored.data.title_romaji)
                        .unwrap_or_else(|| format!("Anime #{}", item.anilist_id.0));
                    let ep_str = ep.to_string();
                    let body = host_notify_text(
                        &state,
                        "host.notify.airing_body",
                        &[("title", title.as_str()), ("episode", ep_str.as_str())],
                        || format!("{title} — Episode {ep} is now airing"),
                    );
                    let _ = app
                        .notification()
                        .builder()
                        .title("Moonreel")
                        .body(body)
                        .show();
                    let _ = db
                        .mark_episode_notified(item.anilist_id, &ep_key, now)
                        .await;
                }
            }
        }
    }
}

fn notify_new_local_files(app: &AppHandle, state: &AppState, added: u32) {
    if !state.settings().notify_new_episodes || added == 0 {
        return;
    }
    let count_str = added.to_string();
    let body = if added == 1 {
        host_notify_text(state, "host.notify.new_local_one", &[], || {
            "1 new anime episode detected in your library".to_string()
        })
    } else {
        host_notify_text(
            state,
            "host.notify.new_local_other",
            &[("count", count_str.as_str())],
            || format!("{added} new anime episodes detected in your library"),
        )
    };
    let _ = app
        .notification()
        .builder()
        .title("Moonreel")
        .body(body)
        .show();
}

fn host_notify_text(
    state: &AppState,
    key: &str,
    values: &[(&str, &str)],
    fallback: impl FnOnce() -> String,
) -> String {
    let template = state
        .settings_store()
        .ok()
        .and_then(|store| store.internal().host_strings.get(key).cloned());
    match template {
        Some(template) if !template.is_empty() => {
            moonreel_common::host_text::fill(&template, values)
        }
        _ => fallback(),
    }
}

#[cfg(test)]
#[path = "start_test.rs"]
mod start_test;
