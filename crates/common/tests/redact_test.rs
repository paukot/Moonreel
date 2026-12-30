// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_common::redact::{Redactor, hide_words, mark_query, mark_title};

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

#[test]
fn a_marked_value_cannot_end_its_own_mark() {
    assert_eq!(mark_query("one piece"), "⟨query:one piece⟩");
    assert_eq!(mark_title("a⟩b⟨c"), "⟨title:abc⟩");
}

#[test]
fn words_are_hidden_where_they_stand_alone() {
    for (text, words, expected) in [
        (
            "no results for one piece!",
            "one piece",
            "no results for <query>!",
        ),
        ("GET q=one+piece&x", "one piece", "GET q=<query>&x"),
        ("GET one%20piece", "one piece", "GET <query>"),
        // Inside a longer word it is another word.
        ("lonely pieces", "one piece", "lonely pieces"),
        ("exit 86, then 1860", "86", "exit <query>, then 1860"),
        ("a b c", "a", "a b c"),
        ("nothing", "  ", "nothing"),
    ] {
        assert_eq!(
            hide_words(text, words, "<query>"),
            expected,
            "{words} in {text}"
        );
    }
}

#[test]
fn a_token_and_a_client_id_are_never_kept() {
    let redactor = Redactor::new(None);
    for (line, expected) in [
        (
            r#"MAL: {"access_token":"abc.DEF-123","expires_in":3600}"#,
            r#"MAL: {"access_token":"<secret>","expires_in":3600}"#,
        ),
        (
            "Authorization: Bearer 0123456789abcdef.",
            "Authorization: Bearer <secret>",
        ),
        (
            "refresh_token=0123456789&client_id=0123456789 refused",
            "refresh_token=<secret>&client_id=<secret> refused",
        ),
        (
            "got eyJhbGciOiJub25lIn0.eyJleHAiOjF9.x here",
            "got <secret> here",
        ),
        ("the client_id was refused", "the client_id was refused"),
        ("Bearer of news", "Bearer of news"),
    ] {
        assert_eq!(redactor.redact(line), expected, "for {line}");
    }
}
