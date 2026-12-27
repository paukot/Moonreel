// SPDX-License-Identifier: GPL-3.0-or-later

use serde_json::{Value, json};

use super::{AppChanges, Schedule};

const HOUR: i64 = 60 * 60;

#[test]
fn it_looks_once_a_day_and_an_hour_after_a_failure() {
    let mut schedule = Schedule::default();
    assert!(schedule.is_due(true, 1000));

    schedule.has_answered(1000);
    assert!(!schedule.is_due(true, 1000 + 24 * HOUR - 1));
    assert!(schedule.is_due(true, 1000 + 24 * HOUR));

    schedule.has_failed(1000);
    assert!(!schedule.is_due(true, 1000 + HOUR - 1));
    assert!(schedule.is_due(true, 1000 + HOUR));

    schedule.has_answered(1000);
    assert!(schedule.is_due(true, 999), "the clock was set back");
}

#[test]
fn switched_off_it_looks_in_a_chosen_channel_until_that_has_answered() {
    assert!(!Schedule::default().is_due(false, 1000));

    let mut schedule = Schedule::of_a_chosen_channel();
    assert!(schedule.is_due(false, 1000));
    schedule.has_failed(1000);
    assert!(!schedule.is_due(false, 1000 + HOUR - 1));
    assert!(schedule.is_due(false, 1000 + HOUR));
    schedule.has_answered(1000);
    assert!(!schedule.is_due(false, 1000 + 24 * HOUR));
}

fn changes() -> Value {
    json!({
        "version": "0.2.0",
        "date": "2027-03-01",
        "intro": ["A small one."],
        "sections": [{ "kind": "new", "points": ["Something."] }],
    })
}

#[test]
fn only_an_entry_that_can_be_shown_is_taken() {
    let taken = |changes: &Value| AppChanges::checked(changes, "0.2.0").is_some();
    assert!(taken(&changes()));

    let points = |points: Value| json!([{ "kind": "fixed", "points": points }]);
    assert!(taken(&with("sections", points(json!(["a".repeat(500)])))));
    for (field, value) in [
        ("version", json!("0.3.0")),
        ("date", json!("2027-02-30")),
        ("date", json!("yesterday")),
        ("date", json!("2027-03-01T00:00:00")),
        ("intro", json!(["  "])),
        ("intro", json!("a text")),
        ("sections", points(json!([]))),
        ("sections", points(json!(["a".repeat(501)]))),
        ("sections", points(json!(vec!["a"; 60]))),
        ("sections", points(json!(["a\u{1b}[31mb"]))),
        ("sections", json!([{ "kind": "removed", "points": ["a"] }])),
    ] {
        let changes = with(field, value);
        assert!(!taken(&changes), "{changes}");
    }

    let mut empty = with("sections", json!([]));
    empty["intro"] = json!([]);
    assert!(!taken(&empty));
}

fn with(field: &str, value: Value) -> Value {
    let mut changes = changes();
    changes[field] = value;
    changes
}
