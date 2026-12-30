// SPDX-License-Identifier: GPL-3.0-or-later

#[path = "src/updater_key.rs"]
mod updater_key;

/// Naming the commands here closes them to every window whose capability does not grant
/// `allow-<command>`. Without it, any window may call any registered command.
const COMMANDS: &[&str] = &[
    "app_bootstrap",
    "app_show_window",
    "app_log",
    "app_licences",
    "app_open_external",
    "app_read_log",
    "app_reset",
    "app_restore_backup",
    "app_start_fresh",
    "app_open_logs_folder",
    "app_export_diagnostics",
    "app_quit",
    "app_set_host_strings",
    "catalog_rows",
    "catalog_taste",
    "catalog_schedule",
    "catalog_filters",
    "catalog_studio",
    "catalog_staff",
    "catalog_character",
    "catalog_cast",
    "catalog_open_link",
    "catalog_rematch",
    "catalog_search",
    "catalog_search_metadata",
    "catalog_search_own",
    "catalog_check_connection",
    "catalog_discover",
    "catalog_show",
    "catalog_episode_metadata",
    "history_clear",
    "history_forget_search",
    "history_hide_continue",
    "history_list",
    "history_recent_searches",
    "history_record_search",
    "history_remove",
    "library_export",
    "library_import",
    "library_list",
    "library_remove",
    "library_remove_many",
    "library_set_entry",
    "library_set_statuses",
    "local_availability",
    "local_group_files",
    "local_group_match",
    "local_reveal_file",
    "local_root_add",
    "local_root_remove",
    "local_root_set_enabled",
    "local_roots_list",
    "local_scan",
    "local_show_files",
    "local_show_groups",
    "local_shows",
    "local_purge_missing",
    "local_unmatched_list",
    "notifications_list",
    "notifications_mark_read",
    "player_command",
    "player_list_backends",
    "player_pick_subtitle",
    "player_show_playback",
    "player_forget_playback",
    "player_play",
    "player_state",
    "progress_set",
    "settings_choose_path",
    "settings_get_all",
    "settings_reset",
    "settings_set",
    "setup_accept_notice",
    "setup_choose_path",
    "setup_clear_path",
    "setup_finish",
    "setup_status",
    "stats_overview",
    "trackers_begin_login",
    "trackers_conflict_resolve",
    "trackers_conflicts_list",
    "trackers_disconnect",
    "trackers_finish_login",
    "trackers_queue",
    "trackers_retry",
    "trackers_status",
    "trackers_sync_now",
    "updates_cancel_app",
    "updates_check_app",
    "updates_install_app",
    "updates_restart_app",
    "updates_skip_app",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;

    println!("cargo::rerun-if-env-changed=MOONREEL_PUBLISH");
    println!("cargo::rerun-if-changed=tauri.conf.json");
    let publish = std::env::var("MOONREEL_PUBLISH").is_ok_and(|value| value == "1");
    let configuration = std::fs::read_to_string("tauri.conf.json")?;
    let key = updater_key::key(&configuration, publish)?;
    println!("cargo::rustc-env=MOONREEL_UPDATER_KEY={key}");
    Ok(())
}
