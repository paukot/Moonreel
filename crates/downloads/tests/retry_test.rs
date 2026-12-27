// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_downloads::retry::{InARow, is_worth_it, longest_wait, wait};

#[test]
fn the_waits_grow_and_then_stay() {
    let waits = [1, 2, 3, 4, 100].map(|failures| wait(failures).as_secs());
    assert_eq!(waits, [30, 120, 600, 600, 600]);
    assert_eq!(longest_wait().as_secs(), 600);
}

#[test]
fn only_what_can_change_by_itself_is_tried_again() {
    let again = [
        "downloads.stalled",
        "downloads.tool_failed",
        "engine.network",
        "engine.timeout",
        "engine.parse_failed",
        "storage.io",
    ];
    let never = [
        "app.internal",
        "downloads.disk_full",
        "downloads.duplicate",
        "downloads.file_exists",
        "downloads.permission_denied",
        "downloads.proxy_unsupported",
        "downloads.tool_missing",
        "engine.episode_not_released",
        "engine.no_sources",
        "engine.pack_revoked",
    ];
    assert!(again.iter().all(|code| is_worth_it(code)));
    assert!(!never.iter().any(|code| is_worth_it(code)));
}

#[test]
fn three_jobs_in_a_row_stop_the_queue() {
    let mut row = InARow::default();
    assert!(!row.failed(1, "engine.timeout"));
    // The same job again says nothing new.
    assert!(!row.failed(1, "engine.timeout"));
    assert!(!row.failed(2, "engine.network"));
    // Not the engine's fault, and no sign that it works either.
    assert!(!row.failed(4, "downloads.tool_missing"));
    assert!(row.failed(3, "engine.timeout"));
    // After that it counts anew.
    assert!(!row.failed(4, "engine.timeout"));
}

#[test]
fn an_engine_that_answers_ends_the_row() {
    let mut row = InARow::default();
    row.failed(1, "engine.timeout");
    row.failed(2, "engine.timeout");
    assert!(!row.failed(3, "engine.no_sources"));
    assert!(!row.failed(4, "engine.timeout"));
    row.failed(5, "engine.timeout");
    row.end();
    assert!(!row.failed(6, "engine.timeout"));
}
