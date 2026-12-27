// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, Mode};
use moonreel_downloads::job::{DownloadStatus, JobState};
use moonreel_downloads::{
    Batch, BatchProgress, DownloadChanged, DownloadEvent, Notice, QueueSummary, StopReason,
};

fn changed(id: i64, state: JobState, progress: Option<f64>) -> DownloadEvent {
    let patch = DownloadStatus {
        anilist_id: AnilistId(1),
        title: "A Show".into(),
        mode: Mode::Sub,
        state,
        tool: None,
        progress,
        received_bytes: 0,
        total_bytes: None,
        fragments_done: None,
        fragments_total: None,
        speed_bps: None,
        eta_seconds: None,
        quality_actual: None,
        subtitle_warning: None,
        attempts: 0,
        error: None,
        retry_at: None,
    };
    DownloadEvent::Changed(DownloadChanged { id, patch })
}

fn ended(id: i64, failed: bool) -> DownloadEvent {
    DownloadEvent::Ended { id, failed }
}

/// The queue with `active` and `waiting` jobs, out of those listed.
fn queue(active: u32, waiting: u32, order: &[i64]) -> QueueSummary {
    QueueSummary {
        active,
        waiting,
        order: order.to_vec(),
        ..QueueSummary::default()
    }
}

fn at(batch: &Batch, queue: &QueueSummary) -> (u32, u32, u8) {
    let BatchProgress {
        done,
        total,
        percent,
    } = batch.progress(queue);
    (done, total, percent)
}

#[test]
fn what_runs_counts_for_as_far_as_it_is() {
    let mut batch = Batch::default();
    let now = queue(2, 2, &[1, 2, 3, 4]);
    batch.hear(&DownloadEvent::Queue(now.clone()));
    assert_eq!(at(&batch, &now), (0, 4, 0));

    batch.hear(&changed(1, JobState::Downloading, Some(0.5)));
    batch.hear(&changed(2, JobState::Resolving, None));
    assert_eq!(at(&batch, &now), (0, 4, 12));

    batch.hear(&ended(1, false));
    let now = queue(1, 2, &[1, 2, 3, 4]);
    assert_eq!(at(&batch, &now), (1, 4, 25));
    // Paused by itself, it is no part of the sum until it goes on.
    batch.hear(&changed(2, JobState::Paused, Some(0.8)));
    assert_eq!(at(&batch, &queue(0, 2, &[1, 2, 3, 4])), (1, 3, 33));
}

#[test]
fn a_job_that_failed_is_done_with_until_it_is_tried_again() {
    let mut batch = Batch::default();
    batch.hear(&ended(1, true));
    let now = queue(1, 0, &[1, 2]);
    assert_eq!(at(&batch, &now), (0, 2, 50));
    batch.hear(&changed(1, JobState::Failed, None));
    assert_eq!(at(&batch, &now), (0, 2, 50));

    batch.hear(&changed(1, JobState::Queued, None));
    assert_eq!(at(&batch, &queue(1, 1, &[1, 2])), (0, 2, 0));
}

#[test]
fn a_job_that_is_taken_away_takes_its_part_along() {
    let mut batch = Batch::default();
    batch.hear(&changed(1, JobState::Downloading, Some(0.9)));
    batch.hear(&ended(2, true));
    let now = queue(0, 1, &[3]);
    batch.hear(&DownloadEvent::Queue(now.clone()));
    assert_eq!(at(&batch, &now), (0, 1, 0));
}

#[test]
fn the_count_starts_again_once_nothing_is_left_to_do() {
    let mut batch = Batch::default();
    batch.hear(&ended(1, false));
    batch.hear(&DownloadEvent::Queue(queue(0, 0, &[1])));
    let now = queue(1, 0, &[1, 2]);
    assert_eq!(at(&batch, &now), (0, 1, 0));
}

/// The queue as it pauses: by itself for `code`, or by hand.
fn paused(active: u32, waiting: u32, code: Option<&str>) -> QueueSummary {
    QueueSummary {
        paused: true,
        paused_by: code.map(CommandError::new),
        ..queue(active, waiting, &[1, 2, 3])
    }
}

/// What the batch says after each of the events.
fn said(events: &[DownloadEvent]) -> Vec<Notice> {
    let mut batch = Batch::default();
    events
        .iter()
        .filter_map(|event| batch.hear(event))
        .collect()
}

fn now(queue: QueueSummary) -> DownloadEvent {
    DownloadEvent::Queue(queue)
}

#[test]
fn what_there_is_to_say_once_the_downloads_go_no_further() {
    let running = || now(queue(1, 1, &[1, 2, 3]));
    let empty = || now(queue(0, 0, &[1, 2, 3]));
    let done = |done, failed| vec![Notice::Done { done, failed }];
    let stopped = |reason| vec![Notice::Stopped(reason)];
    for (name, events, expected) in [
        (
            "one notice for the batch, whatever was added in between",
            vec![
                running(),
                ended(1, false),
                running(),
                ended(2, true),
                ended(3, false),
                empty(),
            ],
            done(2, 1),
        ),
        (
            "only failures",
            vec![running(), ended(1, true), empty()],
            done(0, 1),
        ),
        ("all taken away again", vec![running(), empty()], vec![]),
        (
            "nothing was running",
            vec![ended(1, false), empty()],
            vec![],
        ),
        (
            "paused by hand",
            vec![running(), ended(1, false), now(paused(0, 2, None))],
            vec![],
        ),
        (
            "a full disk",
            vec![running(), now(paused(0, 2, Some("downloads.disk_full")))],
            stopped(StopReason::DiskFull),
        ),
        (
            "failures in a row, said when the last running one is over",
            vec![
                running(),
                now(paused(1, 1, Some("engine.no_streams"))),
                now(paused(0, 1, Some("engine.no_streams"))),
            ],
            stopped(StopReason::Failures),
        ),
        (
            "the database",
            vec![running(), now(paused(0, 2, Some("storage.failed")))],
            stopped(StopReason::Other),
        ),
    ] {
        assert_eq!(said(&events), expected, "{name}");
    }
}

#[test]
fn a_batch_that_stopped_counts_what_it_had_once_it_goes_on() {
    let events = [
        now(queue(1, 1, &[1, 2])),
        ended(1, false),
        now(paused(0, 1, Some("downloads.disk_full"))),
        now(queue(1, 0, &[1, 2])),
        ended(2, false),
        now(queue(0, 0, &[1, 2])),
    ];
    let expected = [
        Notice::Stopped(StopReason::DiskFull),
        Notice::Done { done: 2, failed: 0 },
    ];
    assert_eq!(said(&events), expected);
}

/// Out of three jobs, of which `paused_jobs` were paused by hand, each on its own.
fn set_aside(active: u32, waiting: u32, paused_jobs: u32) -> QueueSummary {
    QueueSummary {
        paused_jobs,
        ..queue(active, waiting, &[1, 2, 3])
    }
}

#[test]
fn a_job_that_was_paused_by_hand_is_still_to_be_done() {
    let done = |done, failed| Notice::Done { done, failed };
    for (name, events, expected) in [
        (
            "the last one is paused, and the batch goes on with it later",
            vec![
                now(set_aside(1, 1, 0)),
                ended(1, false),
                now(set_aside(1, 0, 0)),
                now(set_aside(0, 0, 1)),
                now(set_aside(1, 0, 0)),
                ended(2, false),
                now(set_aside(0, 0, 0)),
            ],
            vec![done(2, 0)],
        ),
        (
            "paused while another still ran, which ends",
            vec![
                now(set_aside(2, 0, 0)),
                now(set_aside(1, 0, 1)),
                ended(1, false),
                now(set_aside(0, 0, 1)),
            ],
            vec![done(1, 0)],
        ),
        (
            "what is added after that notice is a batch of its own",
            vec![
                now(set_aside(2, 0, 0)),
                now(set_aside(1, 0, 1)),
                ended(1, false),
                now(set_aside(0, 0, 1)),
                now(set_aside(1, 0, 1)),
                ended(2, false),
                now(set_aside(0, 0, 1)),
            ],
            vec![done(1, 0), done(1, 0)],
        ),
        (
            "a failure among the others",
            vec![
                now(set_aside(2, 0, 0)),
                now(set_aside(1, 0, 1)),
                ended(1, true),
                now(set_aside(0, 0, 1)),
            ],
            vec![done(0, 1)],
        ),
        (
            "the paused job that stopped the batch is taken away, and the count starts again",
            vec![
                now(set_aside(1, 1, 0)),
                ended(1, false),
                now(set_aside(1, 0, 0)),
                now(set_aside(0, 0, 1)),
                now(set_aside(0, 0, 0)),
                now(set_aside(1, 0, 0)),
                ended(3, false),
                now(set_aside(0, 0, 0)),
            ],
            vec![done(1, 0)],
        ),
        (
            "the paused job is taken away after the notice",
            vec![
                now(set_aside(2, 0, 0)),
                now(set_aside(1, 0, 1)),
                ended(1, false),
                now(set_aside(0, 0, 1)),
                now(set_aside(0, 0, 0)),
            ],
            vec![done(1, 0)],
        ),
        (
            "one that was paused before the batch began does not hold it back",
            vec![
                now(set_aside(0, 0, 1)),
                now(set_aside(2, 0, 1)),
                ended(1, false),
                now(set_aside(1, 0, 1)),
                // Taken away: the last thing left was not paused.
                now(set_aside(0, 0, 1)),
            ],
            vec![done(1, 0)],
        ),
        (
            "the old one goes on, and the last is paused in its place",
            vec![
                now(set_aside(0, 0, 1)),
                now(set_aside(2, 0, 0)),
                ended(1, false),
                now(set_aside(1, 0, 0)),
                now(set_aside(0, 0, 1)),
            ],
            vec![],
        ),
    ] {
        assert_eq!(said(&events), expected, "{name}");
    }
}
