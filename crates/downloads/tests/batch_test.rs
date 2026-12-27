// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::{AnilistId, Mode};
use moonreel_downloads::job::{DownloadStatus, JobState};
use moonreel_downloads::{Batch, BatchProgress, DownloadChanged, DownloadEvent, QueueSummary};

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
