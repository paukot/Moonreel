// SPDX-License-Identifier: GPL-3.0-or-later

/// Naming the commands here closes them to every window whose capability does not grant
/// `allow-<command>`. Without it, any window may call any registered command.
const COMMANDS: &[&str] = &[
    "app_bootstrap",
    "app_close_answer",
    "app_log",
    "app_open_external",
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
    "engine_episodes",
    "engine_search",
    "engine_self_test",
    "engine_status",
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
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
