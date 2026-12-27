// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::fs;

use moonreel_tools::distro::{Packages, of_release, of_system};
use tempfile::TempDir;

fn family(os_release: &str) -> Option<&'static str> {
    match of_release(os_release) {
        Packages::ByCommand(install) => Some(install.family),
        Packages::Image => Some("image"),
        Packages::Unknown => None,
    }
}

#[test]
fn a_distribution_is_known_by_its_name_or_what_it_is_like() {
    let cases = [
        ("NAME=\"Arch Linux\"\nID=arch\n", Some("arch")),
        ("ID=cachyos\nID_LIKE=arch\n", Some("arch")),
        ("ID=pop\nID_LIKE=\"ubuntu debian\"\n", Some("debian")),
        (
            "ID=\"linuxmint\"\nID_LIKE=\"ubuntu debian\"\n",
            Some("debian"),
        ),
        ("ID=nobara\nID_LIKE=fedora\n", Some("fedora")),
        (
            "ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n",
            Some("opensuse"),
        ),
        ("ID=steamos\nID_LIKE=arch\n", Some("image")),
        (
            "ID=fedora\nVARIANT_ID=silverblue\nOSTREE_VERSION='43.20251201.0'\n",
            Some("image"),
        ),
        (
            "ID=bazzite\nID_LIKE=\"fedora\"\nOSTREE_VERSION='43.20251201'\n",
            Some("image"),
        ),
        ("ID=fedora\nVARIANT_ID=workstation\n", Some("fedora")),
        (
            "ID=\"opensuse-microos\"\nID_LIKE=\"suse opensuse opensuse-tumbleweed\"\n",
            Some("image"),
        ),
        (
            "ID=\"opensuse-leap\"\nID_LIKE=\"suse opensuse\"\nVARIANT_ID=\"transactional\"\n",
            Some("image"),
        ),
        ("ID=nixos\n", None),
        ("", None),
    ];
    for (os_release, expected) in cases {
        assert_eq!(family(os_release), expected, "{os_release:?}");
    }
}

#[test]
fn the_command_names_the_three_programs() {
    let install = of_release("ID=debian\n")
        .command()
        .map(|install| install.command);

    assert_eq!(install, Some("sudo apt install mpv yt-dlp ffmpeg"));
}

#[tokio::test]
async fn a_system_started_from_an_image_gets_no_command() {
    let root = TempDir::new().unwrap();
    assert_eq!(of_system(root.path()).await, Packages::Unknown);

    fs::create_dir(root.path().join("etc")).unwrap();
    fs::write(root.path().join("etc/os-release"), "ID=fedora\n").unwrap();
    let install = of_system(root.path()).await.command();
    assert_eq!(install.map(|install| install.family), Some("fedora"));

    fs::create_dir(root.path().join("run")).unwrap();
    fs::write(root.path().join("run/ostree-booted"), "").unwrap();
    assert_eq!(of_system(root.path()).await, Packages::Image);
}
