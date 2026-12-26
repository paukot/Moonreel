// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_tools::distro::of_release;

fn family(os_release: &str) -> Option<&'static str> {
    of_release(os_release).map(|install| install.family)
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
        ("ID=steamos\nID_LIKE=arch\n", None),
        ("ID=nixos\n", None),
        ("", None),
    ];
    for (os_release, expected) in cases {
        assert_eq!(family(os_release), expected, "{os_release:?}");
    }
}

#[test]
fn the_command_names_the_three_programs() {
    let install = of_release("ID=debian\n").map(|install| install.command);

    assert_eq!(install, Some("sudo apt install mpv yt-dlp ffmpeg"));
}
