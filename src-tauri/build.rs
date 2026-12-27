// SPDX-License-Identifier: GPL-3.0-or-later

#[path = "src/updater_key.rs"]
mod updater_key;

/// Naming the commands here closes them to every window whose capability does not grant
/// `allow-<command>`. Without it, any window may call any registered command.
const COMMANDS: &[&str] = &[
    "app_bootstrap",
    "app_close_answer",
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
    "catalog_home",
    "catalog_identify",
    "catalog_match_results",
    "catalog_open_result",
    "catalog_rematch",
    "catalog_search_metadata",
    "catalog_check_connection",
    "catalog_show",
    "downloads_clean_missing",
    "downloads_command",
    "downloads_delete_file",
    "downloads_forget_file",
    "downloads_enqueue",
    "downloads_estimate",
    "downloads_files",
    "downloads_list",
    "downloads_reorder",
    "downloads_rescan",
    "downloads_reveal_file",
    "downloads_template_example",
    "engine_accept_untested",
    "engine_check_updates",
    "engine_discard_untested",
    "engine_episodes",
    "engine_fetch_untested",
    "engine_install_pack",
    "engine_packs",
    "engine_remove_pack",
    "engine_repair",
    "engine_search",
    "engine_self_test",
    "engine_status",
    "engine_use_pack",
    "history_clear",
    "history_forget_search",
    "history_hide_continue",
    "history_import_anicli",
    "history_list",
    "history_recent_searches",
    "history_record_search",
    "history_remove",
    "library_export",
    "library_import",
    "library_list",
    "library_remove",
    "library_set_entry",
    "player_command",
    "player_list_backends",
    "player_play",
    "player_state",
    "progress_set",
    "settings_choose_path",
    "settings_get_all",
    "settings_reset",
    "settings_set",
    "setup_accept_notice",
    "setup_cancel",
    "setup_choose_path",
    "setup_clear_path",
    "setup_finish",
    "setup_install",
    "setup_load_list",
    "setup_remove",
    "setup_status",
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
