// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

//! The answer to a sign-in is taken only for a sign-in that was started here.

use moonreel_common::error::CommandError;
use moonreel_storage::TrackerKind;
use moonreel_trackers::pending::PendingLogins;
use moonreel_trackers::{LoginPayload, LoginStart, TrackerError};
use serde_json::json;

fn started(tracker: TrackerKind, state: &str, code_verifier: Option<&str>) -> LoginStart {
    LoginStart {
        tracker,
        authorize_url: "https://example.invalid/authorize".into(),
        redirect_uri: "moonreel://auth/test".into(),
        state: state.into(),
        code_verifier: code_verifier.map(str::to_string),
    }
}

fn token(state: Option<&str>) -> LoginPayload {
    LoginPayload::Token {
        access_token: "token".into(),
        state: state.map(str::to_string),
    }
}

fn code(state: Option<&str>) -> LoginPayload {
    LoginPayload::Code {
        code: "code".into(),
        state: state.map(str::to_string),
        code_verifier: String::new(),
        client_id: None,
    }
}

#[test]
fn t6_an_answer_with_the_state_that_was_sent_is_taken_once() {
    let pending = PendingLogins::default();
    pending.begin(&started(TrackerKind::Anilist, "al-1", None), 1_000);

    let first = pending.finish(TrackerKind::Anilist, token(Some("al-1")), 1_010);
    let second = pending.finish(TrackerKind::Anilist, token(Some("al-1")), 1_020);

    assert_eq!(first.unwrap(), token(Some("al-1")));
    assert!(matches!(second, Err(TrackerError::AuthStateMismatch)));
}

#[test]
fn t6_another_state_is_refused_and_the_sign_in_waits_on() {
    let pending = PendingLogins::default();
    pending.begin(&started(TrackerKind::Anilist, "al-1", None), 1_000);

    for wrong in ["al-2", "al-", "al-11", ""] {
        let refused = pending.finish(TrackerKind::Anilist, token(Some(wrong)), 1_010);
        assert!(
            matches!(refused, Err(TrackerError::AuthStateMismatch)),
            "{wrong:?}"
        );
    }
    // Its own answer is still taken, and one for the other tracker never was.
    let other = pending.finish(TrackerKind::Mal, code(Some("al-1")), 1_010);
    assert!(matches!(other, Err(TrackerError::AuthStateMismatch)));
    assert!(
        pending
            .finish(TrackerKind::Anilist, token(Some("al-1")), 1_010)
            .is_ok()
    );
}

#[test]
fn t6_an_answer_is_waited_for_ten_minutes_and_no_longer() {
    let pending = PendingLogins::default();
    pending.begin(&started(TrackerKind::Anilist, "al-1", None), 1_000);
    let late = pending.finish(TrackerKind::Anilist, token(Some("al-1")), 1_601);
    assert!(matches!(late, Err(TrackerError::AuthStateMismatch)));

    pending.begin(&started(TrackerKind::Anilist, "al-2", None), 2_000);
    let in_time = pending.finish(TrackerKind::Anilist, token(Some("al-2")), 2_600);
    assert!(in_time.is_ok());
}

#[test]
fn t6_an_answer_typed_in_by_hand_needs_a_sign_in_that_waits() {
    let pending = PendingLogins::default();
    let unasked = pending.finish(TrackerKind::Anilist, token(None), 1_000);
    assert!(matches!(unasked, Err(TrackerError::AuthStateMismatch)));

    pending.begin(&started(TrackerKind::Anilist, "al-1", None), 1_000);
    assert!(
        pending
            .finish(TrackerKind::Anilist, token(None), 1_010)
            .is_ok()
    );
}

#[test]
fn t6_a_code_gets_the_verifier_that_was_kept_and_none_from_the_page() {
    let pending = PendingLogins::default();
    pending.begin(&started(TrackerKind::Mal, "mal-1", Some("kept")), 1_000);
    // What the page sends: a verifier in it is not read.
    let sent: LoginPayload = serde_json::from_value(json!({
        "kind": "code",
        "code": "code",
        "state": "mal-1",
        "code_verifier": "from the page",
        "client_id": null,
    }))
    .unwrap();
    assert_eq!(sent, code(Some("mal-1")));

    let finished = pending.finish(TrackerKind::Mal, sent, 1_010).unwrap();

    let LoginPayload::Code { code_verifier, .. } = finished else {
        panic!("a code stays a code");
    };
    assert_eq!(code_verifier, "kept");
}

#[test]
fn t6_the_verifier_and_the_refusal_cross_to_the_page_as_they_should() {
    let login = started(TrackerKind::Mal, "mal-1", Some("kept"));
    let sent = serde_json::to_value(&login).unwrap();
    assert_eq!(sent.get("code_verifier"), None);
    assert_eq!(sent["state"], "mal-1");

    let refusal = CommandError::from(TrackerError::AuthStateMismatch);
    assert_eq!(refusal.code, "tracker.auth_state_mismatch");
}
