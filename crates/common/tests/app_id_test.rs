// SPDX-License-Identifier: GPL-3.0-or-later

#[test]
fn app_id_is_the_identifier_the_host_is_built_with() {
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../../../src-tauri/tauri.conf.json")).unwrap();

    assert_eq!(config["identifier"], moonreel_common::APP_ID);
}
