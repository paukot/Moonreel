// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use moonreel_common::install_kind::{InstallKind, Installation};

const IMAGE: &str = "/home/someone/Moonreel.AppImage";

#[test]
fn an_image_counts_only_for_the_program_inside_it() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().canonicalize().unwrap();
    let mount = root.join("mount");
    let inside = mount.join("usr/bin/moonreel");
    fs::create_dir_all(inside.parent().unwrap()).unwrap();
    let outside = root.join("usr/bin/moonreel");

    let cases = [
        (
            "inside",
            Some(IMAGE),
            Some(mount.as_path()),
            &inside,
            InstallKind::Appimage,
        ),
        (
            "inherited",
            Some(IMAGE),
            Some(mount.as_path()),
            &outside,
            InstallKind::System,
        ),
        ("no folder", Some(IMAGE), None, &inside, InstallKind::System),
        (
            "an empty folder",
            Some(IMAGE),
            Some(Path::new("")),
            &inside,
            InstallKind::System,
        ),
        (
            "a folder that is gone",
            Some(IMAGE),
            Some(Path::new("/nowhere")),
            &inside,
            InstallKind::System,
        ),
        (
            "only a folder",
            None,
            Some(mount.as_path()),
            &inside,
            InstallKind::System,
        ),
        ("nothing", None, None, &outside, InstallKind::System),
    ];
    for (name, image, image_folder, program, expected) in cases {
        let installation = Installation {
            program,
            image: image.map(OsStr::new),
            image_folder: image_folder.map(Path::as_os_str),
        };
        assert_eq!(InstallKind::of(&installation), expected, "{name}");
        // An image that is only inherited is another program.
        let own = (expected == InstallKind::Appimage).then_some(Path::new(IMAGE));
        assert_eq!(installation.own_image(), own, "{name}");
    }
}
