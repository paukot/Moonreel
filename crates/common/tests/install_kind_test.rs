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
            os: "linux",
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

#[test]
fn what_lies_beside_the_program_tells_the_kinds_of_windows() {
    let cases: [(&[&str], InstallKind); 4] = [
        (&[], InstallKind::System),
        (&["uninstall.exe"], InstallKind::Nsis),
        (&["moonreel.portable"], InstallKind::Portable),
        // Copied out of an installation: the mark is what somebody put there on purpose.
        (
            &["moonreel.portable", "uninstall.exe"],
            InstallKind::Portable,
        ),
    ];
    for (files, expected) in cases {
        let folder = tempfile::tempdir().unwrap();
        for file in files {
            fs::write(folder.path().join(file), "").unwrap();
        }
        let program = folder.path().join("moonreel.exe");
        assert_eq!(of("windows", &program), expected, "{files:?}");
        assert_eq!(of("linux", &program), InstallKind::System, "{files:?}");
    }
}

#[test]
fn a_program_in_a_bundle_came_from_the_disk_image() {
    for (program, expected) in [
        (
            "/Applications/Moonreel.app/Contents/MacOS/moonreel",
            InstallKind::Dmg,
        ),
        ("/opt/homebrew/bin/moonreel", InstallKind::System),
        ("/src/MacOS/moonreel", InstallKind::System),
        ("/src/Moonreel/Contents/MacOS/moonreel", InstallKind::System),
    ] {
        assert_eq!(of("macos", Path::new(program)), expected, "{program}");
    }
}

fn of(os: &str, program: &Path) -> InstallKind {
    InstallKind::of(&Installation {
        os,
        program,
        image: None,
        image_folder: None,
    })
}
