// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use moonreel_downloads::BatchProgress;

use super::line;
use crate::background::TrayView;

/// The texts as the page sends them.
fn texts() -> BTreeMap<String, String> {
    [
        (
            "host.tray.progress",
            "Downloaded {{done}} of {{total}} · {{percent}} %",
        ),
        ("host.tray.paused", "Downloads paused"),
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
