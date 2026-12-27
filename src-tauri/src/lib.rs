// SPDX-License-Identifier: GPL-3.0-or-later

mod appearance;
mod background;
mod catalog;
mod commands;
mod desktop;
mod diagnostics;
mod dialog;
mod downloads;
mod engine;
mod error;
mod folders;
// Public: its names are the contract with the page, whether or not anything raises them yet.
pub mod events;
mod identity;
mod image_protocol;
#[cfg(target_os = "linux")]
mod inhibit;
mod licences;
mod lifecycle;
mod logging;
mod notification;
mod overrides;
mod player;
mod reset;
mod restart;
mod setup;
mod start;
mod state;
#[cfg(test)]
#[cfg(target_os = "linux")]
mod test_bus;
mod tray;
mod updater;
#[cfg(test)]
mod updater_key;
mod updates;
mod web_process;

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use moonreel_common::paths::AppPaths;
use moonreel_downloads::own_temporary_folder;
use moonreel_storage::history_file;
use moonreel_storage::settings::SettingsDefaults;
use tauri::webview::PageLoadEvent;
use tauri::{App, AppHandle, Manager, RunEvent, WebviewWindowBuilder, Window};
use tauri_plugin_window_state::StateFlags;

use crate::engine::Places;
use crate::events::Service;
use crate::folders::Folders;
use crate::logging::Logging;
use crate::overrides::Overrides;
use crate::restart::ThisProgram;
use crate::state::AppState;

/// Longer than a slow machine needs to draw the first screen.
const GO_ON_AFTER: Duration = Duration::from_secs(5);

pub fn run() -> tauri::Result<()> {
    let builder = tauri::Builder::default()
        // First, so that a second start ends before it opens the database or a log file.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _folder| {
            lifecycle::show_window(app);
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
            commands::app::app_close_answer,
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
            commands::catalog::catalog_home,
            commands::catalog::catalog_identify,
            commands::catalog::catalog_match_results,
            commands::catalog::catalog_open_result,
            commands::catalog::catalog_rematch,
            commands::catalog::catalog_search_metadata,
            commands::catalog::catalog_check_connection,
            commands::catalog::catalog_show,
            commands::downloads::downloads_clean_missing,
            commands::downloads::downloads_command,
            commands::downloads::downloads_delete_file,
            commands::downloads::downloads_forget_file,
            commands::downloads::downloads_enqueue,
            commands::downloads::downloads_estimate,
            commands::downloads::downloads_files,
            commands::downloads::downloads_list,
            commands::downloads::downloads_reorder,
            commands::downloads::downloads_rescan,
            commands::downloads::downloads_reveal_file,
            commands::downloads::downloads_template_example,
            commands::engine::engine_accept_untested,
            commands::engine::engine_check_updates,
            commands::engine::engine_discard_untested,
            commands::engine::engine_episodes,
            commands::engine::engine_fetch_untested,
            commands::engine::engine_install_pack,
            commands::engine::engine_packs,
            commands::engine::engine_remove_pack,
            commands::engine::engine_repair,
            commands::engine::engine_search,
            commands::engine::engine_self_test,
            commands::engine::engine_status,
            commands::engine::engine_use_pack,
            commands::history::history_clear,
            commands::history::history_forget_search,
            commands::history::history_hide_continue,
            commands::history::history_import_anicli,
            commands::history::history_list,
            commands::history::history_recent_searches,
            commands::history::history_record_search,
            commands::history::history_remove,
            commands::library::library_export,
            commands::library::library_import,
            commands::library::library_list,
            commands::library::library_remove,
            commands::library::library_set_entry,
            commands::player::player_command,
            commands::player::player_list_backends,
            commands::player::player_play,
            commands::player::player_state,
            commands::library::progress_set,
            commands::settings::settings_choose_path,
            commands::settings::settings_get_all,
            commands::settings::settings_reset,
            commands::settings::settings_set,
            commands::setup::setup_accept_notice,
            commands::setup::setup_cancel,
            commands::setup::setup_choose_path,
            commands::setup::setup_clear_path,
            commands::setup::setup_finish,
            commands::setup::setup_install,
            commands::setup::setup_load_list,
            commands::setup::setup_remove,
            commands::setup::setup_status,
            commands::updates::updates_cancel_app,
            commands::updates::updates_check_app,
            commands::updates::updates_install_app,
            commands::updates::updates_restart_app,
            commands::updates::updates_skip_app,
        ])
        // The window starts hidden so no blank frame is seen, and the page shows it once it
        // has drawn itself.
        .on_page_load(|webview, payload| match payload.event() {
            // Also when it is loaded again: the page before has gone.
            PageLoadEvent::Started => webview.state::<AppState>().set_page_listens(false),
            PageLoadEvent::Finished => go_on_if_the_page_does_not_report(webview.window()),
        })
        .on_window_event(lifecycle::on_window_event)
        .setup(|app| Ok(start(app)?))
        .build(tauri::generate_context!())?;
    let ended = Arc::new(OnceLock::new());
    let at_exit = ended.clone();
    let code = app.run_return(move |app, event| {
        if let RunEvent::Exit = event {
            let state = app.state::<AppState>();
            tauri::async_runtime::block_on(state.close());
            let folders = app.state::<Folders>().inner().clone();
            let temporary = own_temporary_folder(&state.settings().downloads_folder);
            let again = state
                .end()
                .starts_again()
                .then(|| app.state::<ThisProgram>().inner().clone());
            // Set once: the loop ends once.
            let _ = at_exit.set((folders, temporary, again));
        }
    });
    if let Some((folders, temporary, again)) = ended.get() {
        // The loop is over and its windows with it: what "Delete all" was asked for goes now.
        if folders.delete_all().at_exit().is_some() {
            // Only when empty, and it is Moonreel's own.
            let _ = std::fs::remove_dir(temporary);
        }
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
    std::thread::spawn(move || {
        std::thread::sleep(GO_ON_AFTER);
        let state = window.state::<AppState>();
        state.set_page_listens(true);
        let was_closed = state.background().is_hidden();
        if !was_closed && matches!(window.is_visible(), Ok(false)) {
            tracing::warn!("the page did not show the window");
            // Fails only if the window is already gone.
            let _ = window.show();
        }
    });
}

/// The start-up order of docs/03-architecture.md: storage, settings, the catalog, the engine and
/// the player, then the window. An error returned here ends the app without a window, so a storage
/// failure is kept in the state for the page to show.
fn start(app: &mut App) -> tauri::Result<()> {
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
        downloads_folder: paths.default_downloads().to_string_lossy().into_owned(),
        pre_release: app.package_info().version.major == 0,
    };
    let places = Places {
        home: app.path().home_dir()?,
        // Fails on a system without one.
        runtime: app.path().runtime_dir().ok(),
        resources: app.path().resource_dir()?.join("engine/bundled"),
        paths: paths.clone(),
    };
    let mut state = tauri::async_runtime::block_on(AppState::open(
        &paths.database(),
        defaults,
        version,
        logging,
    ));
    state.start_catalog(paths.images(), &overrides);
    state.start_updater(&overrides);
    // A build for testing keeps it with its other data: no run of one touches the user's own.
    let history = match &overrides.data {
        Some(root) => root.join("ani-hsts"),
        None => history_file(|name| std::env::var_os(name), &places.home),
    };
    state.start_history(history);
    let told = tauri::async_runtime::block_on(state.start_services(places, &overrides));
    app.manage(state);
    app.manage(folders);
    app.manage(this_program);
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        start::keep_debug_bounded(&handle.state::<AppState>()).await;
    });
    lifecycle::end_on_signal(app.handle());
    app.handle().on_menu_event(tray::on_menu_event);
    lifecycle::stay_awake(app.handle());
    notification::on_click(app.handle());
    report_the_connection(app.handle());
    let state = app.state::<AppState>();
    if let Ok(updater) = state.updater() {
        updater::forward_events(app.handle(), &updater.service);
    }
    let media = told.as_ref().map(|told| told.media.clone());
    if let (Ok(engine), Ok(player), Some(told)) = (state.engine(), state.player(), told) {
        engine::forward_events(app.handle(), engine);
        player::forward_events(app.handle(), player, told.player);
        identity::forward_events(app.handle(), told.changes);
        downloads::forward_events(app.handle(), told.downloads);
        updates::forward_events(app.handle(), told.updates, state.page_listens());
        if let Ok(updates) = state.updates() {
            updates::forward_packs(app.handle(), updates);
        }
        setup::forward_events(app.handle(), told.setup);
        lifecycle::follow_the_player(app.handle(), player);
    }

    // `create` is false in the configuration, because Tauri makes such windows before this
    // function runs, and a page must not call a command before the state is there.
    let windows = app.config().app.windows.clone();
    let settings = state.settings();
    for window in &windows {
        let window = WebviewWindowBuilder::from_config(app.handle(), window)?;
        let window = appearance::prepare(window, &settings).build()?;
        #[cfg(target_os = "linux")]
        web_process::watch(&window)?;
        // Fails only on a window that is gone already.
        if let Err(error) = appearance::follow_the_system(&window, &settings) {
            tracing::warn!(%error, "the window kept its background");
        }
        if let Some(media) = &media {
            player::give_window(media, &window);
        }
    }
    // The last of the start-up order, so that the window is not kept waiting by it.
    let handle = app.handle().clone();
    start::go_on(&state, move || events::library_changed(&handle, None));
    Ok(())
}

/// From the two that make requests the page is waiting for.
fn report_the_connection(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Ok(engine) = state.engine() {
        events::forward_connection(app, Service::Source, engine.reach());
    }
    if let Ok(catalog) = state.catalog() {
        events::forward_connection(app, Service::Anilist, catalog.reach());
    }
}

fn app_paths(app: &App, overrides: &Overrides) -> tauri::Result<AppPaths> {
    if let Some(root) = &overrides.data {
        let under = |name| root.join(name);
        let paths = AppPaths::new(root.clone(), under("cache"), under("logs"), under("videos"));
        return Ok(paths.for_testing());
    }
    let path = app.path();
    let data = path.app_data_dir()?;
    let logs = if cfg!(target_os = "macos") {
        path.app_log_dir()?
    } else {
        data.join("logs")
    };
    // A minimal Linux system has no videos folder configured.
    let videos = match path.video_dir() {
        Ok(folder) => folder,
        Err(_) => path.home_dir()?.join("Videos"),
    };
    let paths = AppPaths::new(data, path.app_cache_dir()?, logs, videos);
    // Fails on a system without one.
    let runtime = path.runtime_dir().ok();
    Ok(paths.with_system_folders(path.app_config_dir().ok(), runtime.as_deref()))
}
