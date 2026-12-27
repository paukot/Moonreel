// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use moonreel_downloads::{Notice, StopReason};
use tokio::sync::oneshot;
use tokio::time::{Duration, Instant};

use super::{over, words};

fn texts() -> BTreeMap<String, String> {
    [
        ("done_title", "Downloads finished"),
        ("done_body", "Downloaded: {{done}}"),
        ("failed_body", "Downloaded: {{done}} · Failed: {{failed}}"),
        ("stopped_title", "Downloads stopped"),
        ("stopped_disk_full", "The disk is full."),
        (
            "stopped_errors",
            "Several downloads failed one after another.",
        ),
        ("stopped_other", "Moonreel could not go on."),
    ]
    .into_iter()
    .map(|(key, text)| (format!("host.notify.{key}"), text.to_owned()))
    .collect()
}

#[test]
fn each_notice_has_its_words() {
    let done = |done, failed| Notice::Done { done, failed };
    for (notice, title, body) in [
        (done(3, 0), "Downloads finished", "Downloaded: 3"),
        (
            done(2, 1),
            "Downloads finished",
            "Downloaded: 2 · Failed: 1",
        ),
        (
            Notice::Stopped(StopReason::DiskFull),
            "Downloads stopped",
            "The disk is full.",
        ),
        (
            Notice::Stopped(StopReason::Failures),
            "Downloads stopped",
            "Several downloads failed one after another.",
        ),
        (
            Notice::Stopped(StopReason::Other),
            "Downloads stopped",
            "Moonreel could not go on.",
        ),
    ] {
        let expected = (title.to_owned(), body.to_owned());
        assert_eq!(words(&texts(), notice), expected, "{notice:?}");
    }
}

/// How long `over` takes, by the paused clock.
async fn took(closed: oneshot::Receiver<()>) -> Duration {
    let since = Instant::now();
    over(closed).await;
    since.elapsed()
}

#[tokio::test(start_paused = true)]
async fn a_notification_that_stays_is_over_after_a_minute() {
    let (_shown, closed) = oneshot::channel();
    assert_eq!(took(closed).await, Duration::from_secs(60));
}

#[tokio::test(start_paused = true)]
async fn a_closed_notification_is_over_at_once_and_so_is_one_that_was_never_shown() {
    let (shown, closed) = oneshot::channel();
    let _ = shown.send(());
    assert_eq!(took(closed).await, Duration::ZERO);

    let (shown, closed) = oneshot::channel::<()>();
    drop(shown);
    assert_eq!(took(closed).await, Duration::ZERO);
}
