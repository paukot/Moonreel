// SPDX-License-Identifier: GPL-3.0-or-later

//! When a job that failed is tried again without the user, and when the queue stops
//! (docs/06-downloads.md, Automatic retries).

use std::time::Duration;

const WAITS: [Duration; 3] = [
    Duration::from_secs(30),
    Duration::from_secs(2 * 60),
    Duration::from_secs(10 * 60),
];

/// So many different jobs in a row that the engine fails for stop the queue.
const IN_A_ROW: usize = 3;

/// What the source says about an episode. It works, and will say the same in ten minutes.
const ANSWERS: [&str; 4] = [
    "engine.episode_not_released",
    "engine.invalid_episode",
    "engine.no_episodes",
    "engine.no_sources",
];

/// Nothing changes by itself about these either.
const NEEDS_THE_USER: [&str; 15] = [
    "app.internal",
    "downloads.disk_full",
    "downloads.duplicate",
    "downloads.file_exists",
    "downloads.file_missing",
    // The queue has started it over once by itself.
    "downloads.output_invalid",
    "downloads.permission_denied",
    "downloads.proxy_unsupported",
    "downloads.tool_missing",
    "downloads.trash_unavailable",
    "engine.dependency_missing",
    "engine.no_pack",
    "engine.pack_invalid",
    "engine.pack_revoked",
    "engine.runtime_missing",
];

/// Whether trying again without a change can help.
pub fn is_worth_it(code: &str) -> bool {
    !ANSWERS.contains(&code) && !NEEDS_THE_USER.contains(&code)
}

/// How long to wait after the failure with this number, counted from 1.
pub fn wait(failures: u32) -> Duration {
    let place = usize::try_from(failures.saturating_sub(1)).unwrap_or(usize::MAX);
    WAITS[place.min(WAITS.len() - 1)]
}

/// The longest wait there is. A stored time further away comes from another clock.
pub fn longest_wait() -> Duration {
    WAITS[WAITS.len() - 1]
}

/// The jobs that the engine failed for, one after the other.
#[derive(Debug, Default)]
pub struct InARow(Vec<i64>);

impl InARow {
    /// The engine did its part, whatever became of the job then.
    pub fn end(&mut self) {
        self.0.clear();
    }

    /// True when the queue has to stop. The next failure then counts from the beginning.
    pub fn failed(&mut self, job: i64, code: &str) -> bool {
        if ANSWERS.contains(&code) {
            self.end();
        } else if code.starts_with("engine.") && !self.0.contains(&job) {
            self.0.push(job);
        }
        let stops = self.0.len() >= IN_A_ROW;
        if stops {
            self.end();
        }
        stops
    }
}
