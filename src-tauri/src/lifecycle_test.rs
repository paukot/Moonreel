// SPDX-License-Identifier: GPL-3.0-or-later

/// Each test of the runner has its own process, and after the first registration a signal only
/// tells: none of these ends it.
#[cfg(unix)]
#[tokio::test]
async fn the_signals_that_ask_the_app_to_end_are_heard() {
    for (flag, name) in [("-TERM", "SIGTERM"), ("-HUP", "SIGHUP"), ("-INT", "SIGINT")] {
        let heard = super::end_signal().unwrap();
        let sent = std::process::Command::new("kill")
            .args([flag, &std::process::id().to_string()])
            .status()
            .unwrap();
        assert!(sent.success());
        assert_eq!(heard.await, name);
    }
}
