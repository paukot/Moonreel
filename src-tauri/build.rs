// SPDX-License-Identifier: GPL-3.0-or-later

/// Naming the commands here closes them to every window whose capability does not grant
/// `allow-<command>`. Without it, any window may call any registered command.
const COMMANDS: &[&str] = &[
    "app_bootstrap",
    "app_log",
    "app_quit",
    "app_set_host_strings",
    "catalog_home",
    "catalog_identify",
    "catalog_match_results",
    "catalog_open_result",
    "catalog_rematch",
    "catalog_search_metadata",
    "catalog_show",
    "engine_episodes",
    "engine_search",
    "engine_self_test",
    "engine_status",
    "player_command",
    "player_list_backends",
    "player_play",
    "player_state",
    "settings_get_all",
    "settings_reset",
    "settings_set",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
