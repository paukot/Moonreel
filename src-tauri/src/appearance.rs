// SPDX-License-Identifier: GPL-3.0-or-later

//! What the window shows before the page has read the settings: the chosen theme, motion and
//! text size (docs/18-design-workflow.md).

use moonreel_storage::settings::{Settings, Theme};
use serde_json::json;
use tauri::window::Color;
use tauri::{Manager, WebviewWindow, WebviewWindowBuilder, Wry};

const FIRST_PAINT: &str = include_str!("first_paint.js");
/// `color-canvas` of DESIGN.md, in each theme.
const DARK: Color = Color(0x0C, 0x10, 0x18, 0xFF);
const LIGHT: Color = Color(0xF5, 0xF6, 0xF9, 0xFF);

/// Runs before the document is read. Its values are of typed settings: nothing that was typed
/// is run.
fn script(settings: &Settings) -> String {
    let values = json!({
        "theme": settings.theme,
        "motion": settings.reduce_motion,
        "textScale": settings.text_scale,
    });
    format!("(() => {{\n{FIRST_PAINT}\nfirstPaint({values});\n}})();")
}

fn canvas(light: bool) -> Color {
    if light { LIGHT } else { DARK }
}

pub fn prepare<'a, M: Manager<Wry>>(
    window: WebviewWindowBuilder<'a, Wry, M>,
    settings: &Settings,
) -> WebviewWindowBuilder<'a, Wry, M> {
    window
        .initialization_script(script(settings))
        .background_color(canvas(settings.theme == Theme::Light))
}

/// What the system's theme is can only be asked of a window that is there.
pub fn follow_the_system(window: &WebviewWindow, settings: &Settings) -> tauri::Result<()> {
    if settings.theme == Theme::System && window.theme()? == tauri::Theme::Light {
        window.set_background_color(Some(canvas(true)))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "appearance_test.rs"]
mod appearance_test;
