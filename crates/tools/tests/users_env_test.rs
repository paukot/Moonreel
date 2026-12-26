// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]

use std::ffi::OsString;

use moonreel_tools::users_env::users_env;

fn env(vars: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    let own = |(name, value): &(&str, &str)| (name.into(), value.into());
    vars.iter().map(own).collect()
}

#[test]
fn without_an_image_nothing_changes() {
    let vars = env(&[
        ("PATH", "/usr/bin::/bin"),
        ("DISPLAY", ":0"),
        ("ARGV0", "x"),
        ("GTK_THEME", "Breeze"),
        ("APPDIR", ""),
    ]);

    assert_eq!(users_env(vars.clone()), vars);
}

#[test]
fn what_an_image_adds_is_taken_out() {
    let vars = env(&[
        ("APPDIR", "/tmp/.mount_moon"),
        ("APPIMAGE", "/home/someone/Moonreel.AppImage"),
        ("OWD", "/home/someone"),
        ("PATH", "/tmp/.mount_moon/usr/bin:/usr/bin:/bin"),
        ("LD_LIBRARY_PATH", "/tmp/.mount_moon/usr/lib:"),
        ("GIO_MODULE_DIR", "/tmp/.mount_moon/usr/lib/gio"),
        ("XDG_DATA_DIRS", "/usr/share:/tmp/.mount_moon/usr/share"),
        ("GTK_PATH", "/tmp/.mount_moonlight/lib"),
        // The image's GTK hook sets it over the user's own.
        ("GTK_THEME", "Adwaita:dark"),
        ("WAYLAND_DISPLAY", "wayland-0"),
    ]);

    let expected = env(&[
        ("PATH", "/usr/bin:/bin"),
        ("XDG_DATA_DIRS", "/usr/share"),
        ("GTK_PATH", "/tmp/.mount_moonlight/lib"),
        ("WAYLAND_DISPLAY", "wayland-0"),
    ]);
    assert_eq!(users_env(vars), expected);
}
