// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::Mode;
use moonreel_engine::EngineError;
use moonreel_engine::messages::{Meaning, Run, known_message, strip_ansi, unknown_failure};

/// As upstream's `die` prints it, after a line that means nothing.
fn printed(message: &str) -> String {
    format!("ani-cli: 12: tput: not found\n\u{1b}[2K\r\u{1b}[1;31m{message}\u{1b}[0m\n")
}

#[test]
fn each_message_has_its_code() {
    let plain = Run::bridge(Mode::Dub);
    let selected = Run {
        selected: true,
        ..plain
    };
    // Message, run, code. None is "not an error".
    let table = [
        (
            "Blocked by cloudflare. Try installing curl-impersonate",
            plain,
            Some("engine.cloudflare_blocked"),
        ),
        (
            "Blocked by cloudflare.",
            plain,
            Some("engine.cloudflare_blocked"),
        ),
        (
            "Connection error: could not fetch https://example.invalid/a (no HTTP response; curl exit 28)",
            plain,
            Some("engine.network"),
        ),
        (
            "Request failed: HTTP 503 from https://example.invalid/a",
            plain,
            Some("engine.http_status"),
        ),
        ("No results found!", plain, None),
        ("No results found!", selected, Some("engine.result_shifted")),
        (
            "Episodes not released yet!",
            plain,
            Some("engine.no_episodes"),
        ),
        ("No sources found for dub", plain, Some("engine.no_sources")),
        (
            "Episode is released, but no valid sources!",
            plain,
            Some("engine.no_valid_sources"),
        ),
        (
            "Episode not released!",
            plain,
            Some("engine.episode_not_released"),
        ),
        ("Invalid episode!", plain, Some("engine.invalid_episode")),
        ("Invalid range", plain, Some("engine.invalid_episode")),
        ("Out of range", plain, Some("engine.invalid_episode")),
        (
            "Program fzf not found. Please install it.",
            plain,
            Some("engine.dependency_missing"),
        ),
        (
            "Invalid anime selection",
            selected,
            Some("engine.result_shifted"),
        ),
        (
            "Invalid anime selection",
            plain,
            Some("engine.parse_failed"),
        ),
        (
            "Invalid episode selection",
            selected,
            Some("engine.parse_failed"),
        ),
    ];
    for (message, run, expected) in table {
        let code = match known_message(&printed(message), run) {
            Some(Meaning::Error(error)) => Some(error.code()),
            Some(Meaning::Empty) => None,
            other => panic!("{message}: {other:?}"),
        };
        assert_eq!(code, expected, "{message}");
    }
}

#[test]
fn a_selection_error_after_a_capture_is_the_expected_end() {
    let captured = Run {
        captured: true,
        ..Run::bridge(Mode::Sub)
    };
    for (message, selected) in [
        ("Invalid anime selection", false),
        ("Invalid episode selection", false),
        ("Invalid episode selection", true),
    ] {
        let run = Run {
            selected,
            ..captured
        };
        assert_eq!(
            known_message(&printed(message), run),
            Some(Meaning::ListCaptured),
            "{message}"
        );
    }
}

#[test]
fn a_request_error_wins_over_the_missing_sources_it_causes() {
    let stderr = printed("Request failed: HTTP 404 from https://example.invalid/watch/x/y?ep=1")
        + &printed("No sources found for sub");

    let meaning = known_message(&stderr, Run::bridge(Mode::Sub));

    let Some(Meaning::Error(EngineError::HttpStatus { status, detail })) = meaning else {
        panic!("{meaning:?}")
    };
    assert_eq!(status, "404");
    assert!(
        detail.contains("https://example.invalid/watch/…"),
        "{detail}"
    );
    assert!(!detail.contains("ep=1"), "{detail}");
}

#[test]
fn anything_else_is_unknown_and_keeps_its_text() {
    let stderr = printed("something new");
    assert_eq!(known_message(&stderr, Run::bridge(Mode::Sub)), None);
    // The harmless line alone must not look like a missing program.
    assert_eq!(
        known_message("sh: tput: not found", Run::bridge(Mode::Sub)),
        None
    );

    let EngineError::UpstreamFailed { detail } = unknown_failure(&stderr, Some(1)) else {
        panic!()
    };
    assert!(
        detail.starts_with("exit 1: ") && detail.ends_with("something new"),
        "{detail}"
    );
    assert_eq!(
        unknown_failure("", None),
        EngineError::UpstreamFailed {
            detail: "ended by a signal".into()
        }
    );
}

#[test]
fn long_messages_are_shortened() {
    let EngineError::UpstreamFailed { detail } = unknown_failure(&"é".repeat(9000), Some(1))
    else {
        panic!()
    };
    assert!(detail.chars().count() < 600);
}

#[test]
fn strips_escapes_without_eating_text() {
    assert_eq!(strip_ansi("\u{1b}[2K\r\u{1b}[1;34ma\u{1b}[0m b\n"), "a b\n");
    assert_eq!(strip_ansi("cut \u{1b}["), "cut ");
}
