// SPDX-License-Identifier: GPL-3.0-or-later

// No console window beside the app on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> tauri::Result<()> {
    moonreel_desktop::run()
}
