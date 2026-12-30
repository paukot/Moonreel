// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

//! The answer to a sign-in is taken only for a sign-in that was started here.

use moonreel_common::error::CommandError;
use moonreel_storage::TrackerKind;
use moonreel_trackers::sign_in::{Answer, PendingLogins, tracker_of_link};
use moonreel_trackers::{LoginDetails, LoginStart, TrackerError};

const ANILIST: TrackerKind = TrackerKind::Anilist;
const MAL: TrackerKind = TrackerKind::Mal;

fn started(tracker: TrackerKind, state: &str) -> LoginStart {
    LoginStart {
        tracker,
        authorize_url: "https://example.invalid/authorize".into(),
        paste_url: None,
        details: LoginDetails {
            state: state.into(),
            code_verifier: Some("kept".into()),
            ..LoginDetails::default()
        },
    }
}

/// What the sign-in is finished with, by a link or by what was typed in.
fn by_link(pending: &PendingLogins, link: &str, now: i64) -> Result<String, TrackerError> {
    let tracker = tracker_of_link(link).unwrap_or(MAL);
    let finished = pending.finish_by_link(tracker, link, now)?;
    Ok(finished.0)
}

fn by_hand(pending: &PendingLogins, text: &str, now: i64) -> Result<String, TrackerError> {
    let finished = pending.finish(ANILIST, Answer::read(text)?, now)?;
    Ok(finished.0)
}

fn is_refused(result: &Result<String, TrackerError>) -> bool {
    matches!(result, Err(TrackerError::AuthStateMismatch))
}

#[test]
fn t6_an_answer_with_the_state_that_was_sent_is_taken_once() {
    let pending = PendingLogins::default();
    pending.begin(started(ANILIST, "al-1"), 1_000);
    let link = "moonreel://auth/anilist#access_token=ab.c-d&token_type=Bearer&state=al-1";

    assert_eq!(by_link(&pending, link, 1_010).unwrap(), "ab.c-d");
    assert!(is_refused(&by_link(&pending, link, 1_020)));
}

#[test]
fn t6_a_code_comes_in_the_query_and_gets_the_verifier_that_was_kept() {
    let pending = PendingLogins::default();
    for link in [
        "moonreel://auth/mal?code=a%2Fb&state=mal-1",
        "http://127.0.0.1:24873/callback?code=a%2Fb&state=mal-1",
    ] {
        pending.begin(started(MAL, "mal-1"), 1_000);
        let (code, login) = pending.finish_by_link(MAL, link, 1_010).unwrap();
        assert_eq!(code, "a/b");
        assert_eq!(login.details.code_verifier.as_deref(), Some("kept"));
    }
}

#[test]
fn t6_a_link_with_another_state_or_none_is_refused_and_the_sign_in_waits_on() {
    let pending = PendingLogins::default();
    pending.begin(started(ANILIST, "al-1"), 1_000);

    for wrong in ["&state=al-2", "&state=al-", "&state=al-11", "&state=", ""] {
        let link = format!("moonreel://auth/anilist#access_token=theirs{wrong}");
        assert!(is_refused(&by_link(&pending, &link, 1_010)), "{wrong:?}");
    }
    // Nor does one end it that says it was refused.
    let ended = by_link(
        &pending,
        "moonreel://auth/anilist#error=no&state=al-2",
        1_010,
    );
    assert!(is_refused(&ended));
    // One for the other tracker is none for this one.
    let other = by_link(&pending, "moonreel://auth/mal?code=c&state=al-1", 1_010);
    assert!(is_refused(&other));

    let own = "moonreel://auth/anilist#access_token=mine&state=al-1";
    assert_eq!(by_link(&pending, own, 1_010).unwrap(), "mine");
}

#[test]
fn t6_an_answer_is_waited_for_ten_minutes_and_no_longer() {
    let pending = PendingLogins::default();
    pending.begin(started(ANILIST, "al-1"), 1_000);
    assert!(is_refused(&by_hand(&pending, "token", 1_601)));

    pending.begin(started(ANILIST, "al-2"), 2_000);
    assert_eq!(by_hand(&pending, "token", 2_600).unwrap(), "token");
}

#[test]
fn t6_what_is_typed_in_needs_a_sign_in_that_waits() {
    let pending = PendingLogins::default();
    assert!(is_refused(&by_hand(&pending, "token", 1_000)));

    pending.begin(started(ANILIST, "al-1"), 1_000);
    assert_eq!(by_hand(&pending, "  token\n", 1_010).unwrap(), "token");

    // A whole address is as good as the token in it, and is checked like a link.
    pending.begin(started(ANILIST, "al-1"), 1_000);
    let theirs = "moonreel://auth/anilist#access_token=token&state=al-2";
    assert!(is_refused(&by_hand(&pending, theirs, 1_010)));
    let mine = "moonreel://auth/anilist#access_token=token&state=al-1";
    assert_eq!(by_hand(&pending, mine, 1_010).unwrap(), "token");
}

#[test]
fn a_no_in_the_browser_ends_the_sign_in() {
    let pending = PendingLogins::default();
    pending.begin(started(MAL, "mal-1"), 1_000);
    let refused = "http://127.0.0.1:24873/callback?error=access_denied&state=mal-1";

    let error = by_link(&pending, refused, 1_010).unwrap_err();

    assert_eq!(CommandError::from(error).code, "tracker.auth_cancelled");
    assert!(is_refused(&by_hand(&pending, "code", 1_020)));
}

#[test]
fn only_the_two_links_are_of_a_tracker() {
    assert_eq!(tracker_of_link("moonreel://auth/anilist#a"), Some(ANILIST));
    assert_eq!(tracker_of_link("moonreel://auth/mal?code=1"), Some(MAL));
    for other in [
        "moonreel://auth/kitsu",
        "moonreel://show/1",
        "https://auth/mal",
        "--flag",
    ] {
        assert_eq!(tracker_of_link(other), None, "{other}");
    }
}

#[test]
fn t6_neither_the_state_nor_the_verifier_crosses_to_the_page_or_into_a_log() {
    let login = started(MAL, "mal-1");
    let sent = serde_json::to_value(&login).unwrap();
    assert_eq!(sent.as_object().unwrap().len(), 3);

    let logged = format!("{login:?}");
    assert!(!logged.contains("mal-1") && !logged.contains("kept"));
}
