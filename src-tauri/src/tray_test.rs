// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use moonreel_downloads::BatchProgress;

use super::{line, toggle_word};
use crate::background::TrayView;

/// The texts as the page sends them.
fn texts() -> BTreeMap<String, String> {
    [
        (
            "host.tray.progress",
            "Downloaded {{done}} of {{total}} · {{percent}} %",
        ),
        ("host.tray.paused", "Downloads paused"),
        ("host.tray.pause_all", "Pause all"),
        ("host.tray.resume_all", "Resume all"),
        ("host.notify.done_title", "Downloads finished"),
    ]
    .map(|(key, text)| (key.to_string(), text.to_string()))
    .into()
}

#[test]
fn the_line_says_how_far_the_downloads_are_or_that_they_wait() {
    let progress = BatchProgress {
        done: 3,
        total: 24,
        percent: 14,
    };
    let view = TrayView {
        paused: false,
        over: false,
        progress,
    };
    assert_eq!(line(&texts(), view), "Downloaded 3 of 24 · 14 %");
    let view = TrayView {
        paused: true,
        over: false,
        progress,
    };
    assert_eq!(line(&texts(), view), "Downloads paused");
    let view = TrayView { over: true, ..view };
    assert_eq!(line(&texts(), view), "Downloads finished");
}

/// Greyed out once nothing is left, it offers no resume of what is not there.
#[test]
fn the_entry_offers_to_resume_only_what_waits() {
    for (paused, over, word) in [
        (false, false, "Pause all"),
        (true, false, "Resume all"),
        (true, true, "Pause all"),
    ] {
        let progress = BatchProgress::default();
        let view = TrayView {
            paused,
            over,
            progress,
        };
        assert_eq!(toggle_word(&texts(), view), word, "{view:?}");
    }
}

#[cfg(target_os = "linux")]
mod watcher {
    use super::super::has_host_on;
    use crate::test_bus::Bus;

    struct Watcher(bool);

    #[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
    impl Watcher {
        #[zbus(property)]
        fn is_status_notifier_host_registered(&self) -> bool {
            self.0
        }
    }

    #[tokio::test]
    async fn there_is_no_tray_without_a_watcher() {
        let bus = Bus::start();
        assert!(!has_host_on(&bus.connect().await).await);
    }

    #[tokio::test]
    async fn there_is_a_tray_only_where_the_watcher_has_a_host() {
        for host in [false, true] {
            let bus = Bus::start();
            let _watcher = bus
                .builder()
                .name("org.kde.StatusNotifierWatcher")
                .unwrap()
                .serve_at("/StatusNotifierWatcher", Watcher(host))
                .unwrap()
                .build()
                .await
                .unwrap();
            assert_eq!(has_host_on(&bus.connect().await).await, host);
        }
    }
}
