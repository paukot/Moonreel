// SPDX-License-Identifier: GPL-3.0-or-later

//! What an installation tells while it runs, and that it always tells how it ended.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::Instant;

use super::{Setup, SetupError, SetupPhase, SetupProgress, lock};

/// A page draws nothing smoother than this, and a fast download sends thousands of pieces.
const BETWEEN_TWO: Duration = Duration::from_millis(200);

/// An installation that runs until this is dropped. That one which panics does not run forever.
pub(super) struct Running {
    pub(super) setup: Arc<Setup>,
    /// None once the end was told.
    sender: Option<watch::Sender<SetupProgress>>,
    told_at: Mutex<Instant>,
}

impl Running {
    pub(super) fn begin(setup: Arc<Setup>, sender: watch::Sender<SetupProgress>) -> Self {
        let first = sender.borrow().clone();
        // Nobody listens when the app is about to end.
        let _ = setup.progress.send(first);
        Self {
            setup,
            sender: Some(sender),
            told_at: Mutex::new(Instant::now()),
        }
    }

    pub(super) fn enter(&self, phase: SetupPhase) {
        self.tell(true, |now| now.phase = phase);
    }

    pub(super) fn downloaded(&self, received: u64, total: u64) {
        let is_first_or_last = received == 0 || received == total;
        self.tell(is_first_or_last, |now| {
            (now.received, now.total) = (received, total);
        });
    }

    /// The status always has the newest numbers, the event only now and then.
    fn tell(&self, at_once: bool, change: impl FnOnce(&mut SetupProgress)) {
        let Some(sender) = &self.sender else { return };
        sender.send_modify(change);
        let mut told_at = lock(&self.told_at);
        if at_once || told_at.elapsed() >= BETWEEN_TWO {
            *told_at = Instant::now();
            let _ = self.setup.progress.send(sender.borrow().clone());
        }
    }

    pub(super) fn end(mut self, result: Result<(), SetupError>) {
        self.finish(result);
    }
}

impl Running {
    fn finish(&mut self, result: Result<(), SetupError>) {
        let Some(sender) = self.sender.take() else {
            return;
        };
        let mut last = sender.borrow().clone();
        let tool = last.tool;
        (last.phase, last.error) = match result {
            Ok(()) => (SetupPhase::Done, None),
            Err(SetupError::Cancelled(_)) => (SetupPhase::Cancelled, None),
            Err(error) => {
                tracing::warn!(tool = tool.name(), %error, "a tool was not installed");
                (SetupPhase::Failed, Some(error.into()))
            }
        };
        if let Some(error) = &last.error {
            lock(&self.setup.failed).insert(tool, error.clone());
        }
        // Before it is told: whoever hears of the end may begin again at once.
        lock(&self.setup.runs).remove(&tool);
        let _ = self.setup.progress.send(last);
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(sender) = &self.sender {
            let tool = sender.borrow().tool;
            self.finish(Err(SetupError::Stopped(tool)));
        }
    }
}
