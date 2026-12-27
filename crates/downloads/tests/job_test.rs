// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! The table of docs/06-downloads.md, States, every other move included.

use moonreel_downloads::QueueSummary;
use moonreel_downloads::job::{Event, JobState, next};

#[test]
fn every_event_in_every_state_does_what_the_table_says() {
    use Event::*;
    use JobState::*;
    let events = [
        Start,
        StartFinished,
        LinksFound,
        Downloaded,
        Placed,
        StartOver,
        Requeue,
        GiveUp,
        Pause,
        Resume,
        Retry,
        Cancel,
    ];
    let table = [
        (
            Queued,
            vec![
                (Start, Resolving),
                (StartFinished, Finishing),
                (Placed, Completed),
                (StartOver, Queued),
                (Pause, Paused),
                (Cancel, Cancelled),
            ],
        ),
        (
            Resolving,
            vec![
                (LinksFound, Downloading),
                (StartOver, Queued),
                (Requeue, Queued),
                (GiveUp, Failed),
                (Pause, Paused),
                (Cancel, Cancelled),
            ],
        ),
        (
            Downloading,
            vec![
                (LinksFound, Downloading),
                (Downloaded, Finishing),
                (StartOver, Queued),
                (Requeue, Queued),
                (GiveUp, Failed),
                (Pause, Paused),
                (Cancel, Cancelled),
            ],
        ),
        (
            Finishing,
            vec![
                (Placed, Completed),
                (StartOver, Queued),
                (Requeue, Queued),
                (GiveUp, Failed),
                (Pause, Paused),
                (Cancel, Cancelled),
            ],
        ),
        (
            Paused,
            vec![
                (Placed, Completed),
                (StartOver, Paused),
                (Resume, Queued),
                (Cancel, Cancelled),
            ],
        ),
        (
            Failed,
            vec![(StartOver, Queued), (Retry, Queued), (Cancel, Cancelled)],
        ),
        (Completed, vec![]),
        (Cancelled, vec![]),
    ];
    for (state, moves) in table {
        for event in events {
            let expected = moves.iter().find(|(known, _)| *known == event);
            let expected = expected.map(|(_, state)| *state);
            assert_eq!(next(state, event), expected, "{state:?}, {event:?}");
        }
    }
}

#[test]
fn downloads_go_on_while_one_runs_or_one_is_waiting_in_a_queue_that_is_not_paused() {
    for (active, waiting, paused, goes_on) in [
        (0, 0, false, false),
        (1, 0, false, true),
        // A job that waits for a retry is one that waits.
        (0, 1, false, true),
        (0, 1, true, false),
        // A queue that pauses itself lets what runs finish.
        (1, 1, true, true),
    ] {
        let summary = QueueSummary {
            active,
            waiting,
            paused,
            ..QueueSummary::default()
        };
        assert_eq!(summary.continues(), goes_on, "{summary:?}");
    }
}
