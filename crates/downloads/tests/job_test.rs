// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! The table of docs/06-downloads.md, States, every other move included.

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
                (Pause, Paused),
                (Cancel, Cancelled),
            ],
        ),
        (
            Resolving,
            vec![
                (LinksFound, Downloading),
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
                (Requeue, Queued),
                (GiveUp, Failed),
                (Pause, Paused),
                (Cancel, Cancelled),
            ],
        ),
        (Paused, vec![(Resume, Queued), (Cancel, Cancelled)]),
        (Failed, vec![(Retry, Queued), (Cancel, Cancelled)]),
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
