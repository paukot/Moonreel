// SPDX-License-Identifier: GPL-3.0-or-later

mod appearance;
mod background;
mod catalog;
mod commands;
mod desktop;
mod diagnostics;
mod dialog;
mod error;
mod folders;
// Public: its names are the contract with the page, whether or not anything raises them yet.
pub mod events;
mod gamepad;
mod identity;
mod image_protocol;
mod licences;
mod lifecycle;
mod local_runtime;
mod logging;
mod notifications;
mod overrides;
mod player;
mod reset;
mod restart;
mod screensaver;
mod start;
mod state;
mod trackers;
mod updater;
#[cfg(test)]
mod updater_key;
mod video_surface;
mod web_process;

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use moonreel_common::paths::AppPaths;
use moonreel_storage::settings::SettingsDefaults;
use tauri::webview::PageLoadEvent;
use tauri::{App, AppHandle, Manager, RunEvent, WebviewWindowBuilder, Window};
use tauri_plugin_window_state::StateFlags;

use crate::events::Service;
use crate::folders::Folders;
use crate::logging::Logging;
use crate::overrides::Overrides;
use crate::restart::ThisProgram;
use crate::start::StartClock;
use crate::state::{AppState, Places};

/// Longer than a slow machine needs to draw the first screen.
const GO_ON_AFTER: Duration = Duration::from_secs(5);

pub fn run() -> tauri::Result<()> {
    let clock = StartClock::begin();
    let builder = tauri::Builder::default()
        // First, so that a second start ends before it opens the database or a log file.
        .plugin(tauri_plugin_single_instance::init(|app, args, _folder| {
            lifecycle::show_window(app);
            for arg in args {
                trackers::open_link(app, arg);
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                // The window is shown once its page has loaded, not when it is restored.
                .with_state_flags(StateFlags::all() - StateFlags::VISIBLE)
                .build(),
        )
        // For the dialogs Rust opens. The page gets no permission of it (G44).
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init());
    // After the single instance, which has to be the first.
    #[cfg(feature = "managed-downloads")]
    let builder = builder.plugin(updater::plugin());
    let app = builder
        .register_asynchronous_uri_scheme_protocol(image_protocol::SCHEME, image_protocol::handle)
        .invoke_handler(tauri::generate_handler![
            commands::app::app_bootstrap,
            commands::app::app_log,
            commands::app::app_licences,
            commands::app::app_open_external,
            commands::app::app_read_log,
            commands::app::app_reset,
            commands::app::app_restore_backup,
            commands::app::app_start_fresh,
            commands::app::app_open_logs_folder,
            commands::app::app_export_diagnostics,
            commands::app::app_quit,
            commands::app::app_set_host_strings,
            commands::app::app_show_window,
            commands::catalog::catalog_rows,
            commands::catalog::catalog_taste,
            commands::catalog::catalog_schedule,
            commands::catalog::catalog_filters,
            commands::catalog::catalog_studio,
            commands::catalog::catalog_staff,
            commands::catalog::catalog_character,
            commands::catalog::catalog_cast,
            commands::catalog::catalog_open_link,
            commands::catalog::catalog_rematch,
            commands::catalog::catalog_search,
            commands::catalog::catalog_search_metadata,
            commands::catalog::catalog_search_own,
            commands::catalog::catalog_check_connection,
            commands::catalog::catalog_show,
            commands::catalog::catalog_episode_metadata,
            commands::local_library::catalog_discover,
            commands::local_library::local_availability,
            commands::local_library::local_group_files,
            commands::local_library::local_group_match,
            commands::local_library::local_reveal_file,
            commands::local_library::local_root_add,
            commands::local_library::local_root_remove,
            commands::local_library::local_root_set_enabled,
            commands::local_library::local_roots_list,
            commands::local_library::local_scan,
            commands::local_library::local_show_files,
            commands::local_library::local_show_groups,
            commands::local_library::local_shows,
            commands::local_library::local_purge_missing,
            commands::local_library::local_unmatched_list,
            commands::history::history_clear,
            commands::history::history_forget_search,
            commands::history::history_hide_continue,
            commands::history::history_list,
            commands::history::history_recent_searches,
            commands::history::history_record_search,
            commands::history::history_remove,
            commands::library::library_add_collection,
            commands::library::library_collections,
            commands::library::library_delete_collection,
            commands::library::library_entry,
            commands::library::library_export,
            commands::library::library_import,
            commands::library::library_list,
            commands::library::library_remove,
            commands::library::library_remove_many,
            commands::library::library_set_entry,
            commands::library::library_set_statuses,
            commands::notifications::notifications_list,
            commands::notifications::notifications_mark_read,
            commands::player::player_command,
            commands::player::player_list_backends,
            commands::player::player_pick_subtitle,
            commands::player::player_show_playback,
            commands::player::player_forget_playback,
            commands::player::player_play,
            commands::player::player_state,
            commands::library::progress_set,
            commands::settings::settings_choose_path,
            commands::settings::settings_get_all,
            commands::settings::settings_reset,
            commands::settings::settings_set,
            commands::setup::setup_accept_notice,
            commands::setup::setup_choose_path,
            commands::setup::setup_clear_path,
            commands::setup::setup_finish,
            commands::setup::setup_status,
            commands::stats::stats_overview,
            commands::trackers::trackers_begin_login,
            commands::trackers::trackers_clients,
            commands::trackers::trackers_compare,
            commands::trackers::trackers_conflict_resolve,
            commands::trackers::trackers_conflicts_list,
            commands::trackers::trackers_disconnect,
            commands::trackers::trackers_finish_login,
            commands::trackers::trackers_missing,
            commands::trackers::trackers_activity,
            commands::trackers::trackers_following,
            commands::trackers::trackers_like,
            commands::trackers::trackers_mal_profile,
            commands::trackers::trackers_mal_show,
            commands::trackers::trackers_profile,
            commands::trackers::trackers_favourites,
            commands::trackers::trackers_set_favourite,
            commands::trackers::trackers_show,
            commands::trackers::trackers_recommend,
            commands::trackers::trackers_notifications,
            commands::trackers::trackers_queue,
            commands::trackers::trackers_retry,
            commands::trackers::trackers_status,
            commands::trackers::trackers_sync_now,
            commands::updates::updates_cancel_app,
            commands::updates::updates_check_app,
            commands::updates::updates_install_app,
            commands::updates::updates_restart_app,
            commands::updates::updates_skip_app,
        ])
        // The window starts hidden so no blank frame is seen, and the page shows it once it
        // has drawn itself.
        .on_page_load(|webview, payload| {
            if matches!(payload.event(), PageLoadEvent::Finished) {
                go_on_if_the_page_does_not_report(webview.window());
            }
        })
        .on_window_event(lifecycle::on_window_event)
        .setup(|app| Ok(start(app, clock)?))
        .build(tauri::generate_context!())?;
    let ended = Arc::new(OnceLock::new());
    let at_exit = ended.clone();
    let code = app.run_return(move |app, event| {
        if let RunEvent::Exit = event {
            let state = app.state::<AppState>();
            // Free the OpenGL render context synchronously on the GTK main thread before
            // `block_on(state.close())` blocks the main loop and shuts down `libmpv`.
            state.video_surface().detach_sync_on_exit();
            tauri::async_runtime::block_on(state.close());
            let folders = app.state::<Folders>().inner().clone();
            let again = state
                .end()
                .starts_again()
                .then(|| app.state::<ThisProgram>().inner().clone());
            // Set once: the loop ends once.
            let _ = at_exit.set((folders, again));
        }
    });
    if let Some((folders, again)) = ended.get() {
        // The loop is over and its windows with it: what "Delete all" was asked for goes now.
        let _ = folders.delete_all().at_exit();
        // Last, when the files are closed and the name of the single instance is given up. There
        // is neither a window nor a log left that could say that it failed.
        if let Some(program) = again {
            let _ = program.start(std::env::vars_os(), folders.home.as_deref());
        }
    }
    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}

/// A page whose script failed never shows its window. It still has to be seen, and closed.
/// Nothing is kept for such a page any longer either.
fn go_on_if_the_page_does_not_report(window: Window) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(GO_ON_AFTER).await;
        let state = window.state::<AppState>();
        let was_closed = state.background().is_hidden();
        if !was_closed && matches!(window.is_visible(), Ok(false)) {
            tracing::warn!("the page did not show the window");
            // Fails only if the window is already gone.
            let _ = window.show();
        }
    });
}

/// The start-up order of docs/03-architecture.md: storage, settings, the catalog, the player,
/// then the window. An error returned here ends the app without a window, so a storage failure
/// is kept in the state for the page to show.
fn start(app: &mut App, clock: StartClock) -> tauri::Result<()> {
    let overrides = overrides::read(|name| std::env::var_os(name));
    // Before anything could put another file in its place.
    let this_program = ThisProgram::read(&overrides);
    let paths = app_paths(app, &overrides)?;
    let folders = Folders {
        paths: paths.clone(),
        home: app.path().home_dir().ok(),
        identifier: app.config().identifier.clone(),
    };
    // A deletion that was cut off is finished before anything is made or opened.
    let finished = folders.delete_all().at_start();
    // A folder that cannot be made shows up as the storage error below.
    let made = paths.create();
    let logging = Logging::start(paths.logs(), app.path().home_dir().ok().as_deref());
    let version = app.package_info().version.to_string();
    tracing::info!(
        version,
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        "Moonreel started"
    );
    if let Err(error) = made {
        tracing::error!(%error, "could not create the app folders");
    }
    if let Some(left) = finished {
        tracing::info!("the deletion of all data was finished");
        for (path, kind) in left {
            tracing::warn!(?path, ?kind, "this could not be deleted");
        }
    }

    let defaults = SettingsDefaults {
        pre_release: app.package_info().version.major == 0,
    };
    let places = Places {
        home: app.path().home_dir()?,
        // Fails on a system without one.
        runtime: app.path().runtime_dir().ok(),
        paths: paths.clone(),
        #[cfg(test)]
        search_path: None,
    };
    let mut state = tauri::async_runtime::block_on(AppState::open(
        &paths.database(),
        defaults,
        version,
        logging,
    ));
    clock.database_is_open();
    state.start_catalog(paths.images(), &overrides);
    let tracker_events = state.start_trackers(paths.data().join("tracker-tokens.json"));
    state.start_updater(&overrides);
    let told = tauri::async_runtime::block_on(state.start_services(places));
    app.manage(state);
    app.manage(folders);
    app.manage(this_program);
    app.manage(overrides);
    app.manage(clock);
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        start::keep_debug_bounded(&handle.state::<AppState>()).await;
    });
    lifecycle::end_on_signal(app.handle());
    report_the_connection(app.handle());
    let state = app.state::<AppState>();
    if let Ok(updater) = state.updater() {
        updater::forward_events(app.handle(), &updater.service);
    }
    if let Some(events) = tracker_events {
        trackers::forward_events(app.handle(), events);
    }
    for arg in std::env::args().skip(1) {
        trackers::open_link(app.handle(), arg);
    }
    if let (Ok(player), Some(told)) = (state.player(), told) {
        player::forward_events(app.handle(), player, told.player);
        identity::forward_events(app.handle(), told.changes);
        lifecycle::follow_the_player(app.handle(), player);
    }

    // `create` is false in the configuration, because Tauri makes such windows before this
    // function runs, and a page must not call a command before the state is there.
    let windows = app.config().app.windows.clone();
    let settings = state.settings();
    for window in &windows {
        let window = WebviewWindowBuilder::from_config(app.handle(), window)?;
        let window = appearance::prepare(window, &settings).build()?;
        web_process::watch(&window)?;
        web_process::keep_few_pictures(&window)?;
        if let Err(error) = state.video_surface().install(&window) {
            tracing::warn!(%error, "embedded video surface could not be installed");
        }
        // Fails only on a window that is gone already.
        if let Err(error) = appearance::follow_the_system(&window, &settings) {
            tracing::warn!(%error, "the window kept its background");
        }
    }
    // The last of the start-up order, so that the window is not kept waiting by it.
    gamepad::start(app.handle().clone());
    let handle = app.handle().clone();
    start::go_on(&state, move || events::library_changed(&handle, None));
    start::start_automation(app.handle().clone());
    Ok(())
}

/// Reports whether AniList can be reached.
fn report_the_connection(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Ok(catalog) = state.catalog() {
        events::forward_connection(app, Service::Anilist, catalog.reach());
    }
}

fn app_paths(app: &App, overrides: &Overrides) -> tauri::Result<AppPaths> {
    if let Some(root) = &overrides.data {
        let under = |name| root.join(name);
        let paths = AppPaths::new(root.clone(), under("cache"), under("logs"));
        return Ok(paths.for_testing());
    }
    let path = app.path();
    let data = path.app_data_dir()?;
    let logs = data.join("logs");
    let paths = AppPaths::new(data, path.app_cache_dir()?, logs);
    // Fails on a system without one.
    let runtime = path.runtime_dir().ok();
    Ok(paths.with_system_folders(path.app_config_dir().ok(), runtime.as_deref()))
}
