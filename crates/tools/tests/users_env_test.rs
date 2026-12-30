// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::OsString;

use moonreel_tools::users_env::{PAGE_HEAP, users_env};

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
fn what_is_meant_for_the_page_stays_with_it() {
    let vars = env(&[("DISPLAY", ":0"), PAGE_HEAP]);
    assert_eq!(users_env(vars), env(&[("DISPLAY", ":0")]));

    // Another value is the user's own.
    let vars = env(&[(PAGE_HEAP.0, "1")]);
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

/// What the start scripts of the built AppImage export, as a run of them showed it, with the
/// image at `/tmp/.mount_moon`. `data_dirs` is what `XDG_DATA_DIRS` then holds.
fn started_from_the_image(data_dirs: &str) -> Vec<(OsString, OsString)> {
    env(&[
        ("APPDIR", "/tmp/.mount_moon"),
        ("HOME", "/home/someone"),
        (
            "PATH",
            "/tmp/.mount_moon/usr/bin/:/tmp/.mount_moon/usr/sbin/:/usr/bin:/bin",
        ),
        (
            "LD_LIBRARY_PATH",
            "/tmp/.mount_moon/usr/lib/:/tmp/.mount_moon/lib64/:",
        ),
        (
            "GSETTINGS_SCHEMA_DIR",
            "/tmp/.mount_moon/usr/share/glib-2.0/schemas/:/tmp/.mount_moon//usr/share/glib-2.0/schemas",
        ),
        ("GTK_DATA_PREFIX", "/tmp/.mount_moon"),
        ("GTK_THEME", "Adwaita:light"),
        (
            "GST_PLUGIN_SYSTEM_PATH_1_0",
            "/tmp/.mount_moon/usr/lib/gstreamer-1.0:",
        ),
        ("PYTHONHOME", "/tmp/.mount_moon/usr/"),
        ("PYTHONDONTWRITEBYTECODE", "1"),
        ("XDG_DATA_DIRS", data_dirs),
    ])
}

#[test]
fn a_user_without_data_folders_gets_none_from_the_image() {
    let vars = started_from_the_image(
        "/tmp/.mount_moon/usr/share/:/tmp/.mount_moon/usr/share:/usr/share:",
    );

    let expected = env(&[("HOME", "/home/someone"), ("PATH", "/usr/bin:/bin")]);
    assert_eq!(users_env(vars), expected);
}

#[test]
fn the_users_data_folders_keep_their_order() {
    let vars = started_from_the_image(
        "/tmp/.mount_moon/usr/share/:/tmp/.mount_moon/usr/share:/usr/share:/usr/local/share:/usr/share",
    );

    let expected = env(&[
        ("HOME", "/home/someone"),
        ("PATH", "/usr/bin:/bin"),
        ("XDG_DATA_DIRS", "/usr/local/share:/usr/share"),
    ]);
    assert_eq!(users_env(vars), expected);
}
