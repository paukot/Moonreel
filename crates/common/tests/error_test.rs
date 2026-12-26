// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use serde_json::json;

#[test]
fn empty_fields_are_left_out() {
    let error = CommandError::new("storage.io").retryable();
    assert_eq!(
        serde_json::to_value(error).unwrap(),
        json!({ "code": "storage.io", "retryable": true })
    );
}

#[test]
fn parameters_and_detail_are_sent() {
    let error = CommandError::new("app.setting_invalid")
        .with_param("key", "ui.theme")
        .with_detail("unknown variant");
    assert_eq!(
        serde_json::to_value(error).unwrap(),
        json!({
            "code": "app.setting_invalid",
            "params": { "key": "ui.theme" },
            "retryable": false,
            "detail": "unknown variant"
        })
    );
}
