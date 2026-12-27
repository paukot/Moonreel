// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_storage::settings::{Settings, SettingsDefaults, SystemOnOff, Theme};

use super::{DARK, LIGHT, script};

/// The colour of `--color-canvas` in the block that starts with `selector`.
fn canvas_of(css: &str, selector: &str) -> String {
    let block = &css[css.find(selector).unwrap()..];
    let value = &block[block.find("--color-canvas: ").unwrap() + "--color-canvas: ".len()..];
    value[..value.find(';').unwrap()].to_owned()
}

#[test]
fn the_window_has_the_canvas_colour_of_the_design() {
    let css = include_str!("../../src/styles/theme.generated.css");
    let hex =
        |colour: tauri::window::Color| format!("#{:02X}{:02X}{:02X}", colour.0, colour.1, colour.2);
    assert_eq!(hex(DARK), canvas_of(css, "@theme"));
    assert_eq!(hex(LIGHT), canvas_of(css, "[data-theme='light']"));
}

#[test]
fn the_script_is_given_the_stored_look() {
    let defaults = SettingsDefaults {
        downloads_folder: "/videos/Moonreel".into(),
        pre_release: false,
    };
    let mut settings = Settings::defaults(&defaults);
    settings.theme = Theme::Light;
    settings.reduce_motion = SystemOnOff::On;
    settings.text_scale = 130;

    let script = script(&settings);

    let call = r#"firstPaint({"motion":"on","textScale":130,"theme":"light"});"#;
    assert!(script.contains(call), "{script}");
}
