// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_tools::version::Version;

#[test]
fn finds_the_version_in_the_first_line() {
    let table = [
        (
            "mpv v0.41.0-dirty Copyright © 2000-2025 mpv/MPlayer/mplayer2 projects\n",
            Some(Version(0, 41, 0)),
        ),
        (
            "mpv 0.34.1 Copyright\n built on 1.2.3",
            Some(Version(0, 34, 1)),
        ),
        (
            "curl 8.23.0-IMPERSONATE (x86_64-pc-linux-gnu) libcurl/8.23.0",
            Some(Version(8, 23, 0)),
        ),
        ("2024.01.01", Some(Version(2024, 1, 1))),
        ("ffmpeg version n7.1 Copyright", Some(Version(7, 1, 0))),
        ("ffmpeg version N-118-gabc Copyright 2000-2026", None),
        ("mpv git-2024-abcdef Copyright 2000", None),
        ("nothing here\nmpv 0.41.0", None),
        ("", None),
    ];
    for (output, expected) in table {
        assert_eq!(Version::find(output), expected, "{output:?}");
    }
}

#[test]
fn versions_compare_by_number() {
    assert!(Version(0, 9, 0) < Version(0, 35, 0));
    assert!(Version(0, 35, 0) < Version(1, 0, 0));
}
