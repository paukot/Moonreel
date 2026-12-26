// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_common::redact::Redactor;

#[test]
fn urls_keep_scheme_host_and_first_segment() {
    let redactor = Redactor::new(None);
    for (line, expected) in [
        (
            "open https://cdn.example/v/secret/a.m3u8?sig=1 now",
            "open https://cdn.example/v/… now",
        ),
        (
            "\"https://cdn.example/v?token=1\"",
            "\"https://cdn.example/v/…\"",
        ),
        ("https://cdn.example?token=1", "https://cdn.example/…"),
        ("https://cdn.example#token=1", "https://cdn.example/…"),
        ("https://cdn.example/v", "https://cdn.example/v"),
        ("https://cdn.example/v/", "https://cdn.example/v"),
        ("https://cdn.example", "https://cdn.example"),
        (
            "socks5://user:p@ss@proxy.example:1080",
            "socks5://proxy.example:1080",
        ),
        (
            "moonreel://auth/anilist#access_token=1",
            "moonreel://auth/anilist/…",
        ),
        (
            "a https://a.example/x/1 b https://b.example/y/2",
            "a https://a.example/x/… b https://b.example/y/…",
        ),
        ("https://a.example/x/it's(1),sig=2", "https://a.example/x/…"),
        ("no address :// here", "no address :// here"),
    ] {
        assert_eq!(redactor.redact(line), expected, "for {line}");
    }
}

#[test]
fn the_home_folder_becomes_a_tilde() {
    let redactor = Redactor::new(Some(Path::new("/home/al")));
    for (line, expected) in [
        ("/home/al/.cache/x and /home/al", "~/.cache/x and ~"),
        ("/home/alice/x", "/home/alice/x"),
        ("\"/home/al\"", "\"~\""),
    ] {
        assert_eq!(redactor.redact(line), expected, "for {line}");
    }
}

#[test]
fn a_windows_home_is_found_in_debug_output_too() {
    let redactor = Redactor::new(Some(Path::new(r"C:\Users\al")));
    assert_eq!(redactor.redact(r"C:\Users\al\x"), r"~\x");
    assert_eq!(redactor.redact(r#""C:\\Users\\al\\x""#), r#""~\\x""#);
}

#[test]
fn a_home_at_the_root_is_not_replaced_everywhere() {
    let redactor = Redactor::new(Some(Path::new("/")));
    assert_eq!(redactor.redact("/usr/bin"), "/usr/bin");
}
