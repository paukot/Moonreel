// SPDX-License-Identifier: GPL-3.0-or-later

use crate::names::{is_folder_name, is_inner_path};

#[test]
fn folder_names() {
    let longest = "a".repeat(64);
    for good in [
        "5.2.4-made-up-1",
        "9.1-20261130",
        "0",
        "a_b",
        "console",
        "com10",
        &longest,
    ] {
        assert!(is_folder_name(good), "{good:?}");
    }
    let too_long = "a".repeat(65);
    for bad in [
        "", ".", "..", "a..b", "a.", ".a", "-a", "_a", "A", "a b", "a/b", "a\\b", "../x", "/etc",
        "c:", "é", "a\n", "con", "nul.txt", "com1", "lpt9.x", &too_long,
    ] {
        assert!(!is_folder_name(bad), "{bad:?}");
    }
}

#[test]
fn paths_inside_an_archive() {
    for good in [
        "yt-dlp",
        "yt-dlp.exe",
        "a-1.0/bin/ffmpeg",
        "A b/c+d",
        "lib/lib",
    ] {
        assert!(is_inner_path(good), "{good:?}");
    }
    for bad in [
        "", "/a", "a/", "a//b", ".", "..", "../a", "a/../b", "a/./b", "a\\b", "C:/a", "a:b",
        "a/CON", "a/aux.h", "a\0", "a\nb", "a/b.", "a /b", "a/b ",
    ] {
        assert!(!is_inner_path(bad), "{bad:?}");
    }
}
