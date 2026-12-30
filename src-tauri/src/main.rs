// SPDX-License-Identifier: GPL-3.0-or-later

fn main() -> tauri::Result<()> {
    // Set LC_NUMERIC once before any worker threads spawn (required by libmpv).
    moonreel_player::embedded::reset_lc_numeric();
    moonreel_desktop::run()
}
