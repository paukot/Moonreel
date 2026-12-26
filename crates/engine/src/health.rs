// SPDX-License-Identifier: GPL-3.0-or-later

//! The health log and the rule that says when the source may have changed
//! (docs/04-engine-ani-cli.md, Health).

use std::collections::{HashSet, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use moonreel_common::time::unix_now;
use moonreel_storage::{Database, HealthRow};
use sha2::{Digest, Sha256};
use tokio::sync::watch;
use tokio::time::Instant;

use crate::error::EngineError;
use crate::service::or_default;
use crate::types::{EngineMode, Operation};

#[cfg(test)]
#[path = "health_test.rs"]
mod health_test;

const WINDOW: Duration = Duration::from_secs(10 * 60);
const FAILURES: usize = 3;
const SHOWS: usize = 2;

pub(crate) struct Health {
    database: Database,
    /// Since the last success, oldest first. In memory: a new start begins anew.
    failures: Mutex<VecDeque<(Instant, String)>>,
    banner: watch::Sender<bool>,
}

/// One operation that has ended.
pub(crate) struct Entry<'a> {
    pub operation: Operation,
    pub pack: &'a str,
    pub mode: EngineMode,
    /// Whatever tells one show from another; for a search its query.
    pub show: &'a str,
    pub error: Option<&'a EngineError>,
    pub took: Duration,
    /// Its failure is the one of a search that already has its own row.
    pub repeats: bool,
}

impl Health {
    pub fn new(database: Database) -> Self {
        Self {
            database,
            failures: Mutex::default(),
            banner: watch::Sender::new(false),
        }
    }

    /// Whether the banner "the source may have changed" is due, and every change of that.
    pub fn banner(&self) -> watch::Receiver<bool> {
        self.banner.subscribe()
    }

    /// Nothing is written for a cancelled operation: it says nothing about the source.
    pub async fn record(&self, entry: Entry<'_>) {
        if entry.error == Some(&EngineError::Cancelled) {
            return;
        }
        // Neither a title nor an ID has a place in the log.
        let show = hex::encode(&Sha256::digest(entry.show)[..8]);
        if !entry.repeats {
            self.apply_rule(&show, entry.error);
        }
        let row = HealthRow {
            at: unix_now(),
            op: match entry.operation {
                Operation::Selftest => "selftest",
                Operation::Search => "search",
                Operation::Episodes => "episodes",
                Operation::Resolve => "resolve",
            }
            .into(),
            pack_id: entry.pack.into(),
            mode: match entry.mode {
                EngineMode::Bridge => "bridge",
                EngineMode::Fallback => "fallback",
            }
            .into(),
            outcome: entry.error.map_or("ok", EngineError::code).into(),
            show_key: Some(show),
            duration_ms: i64::try_from(entry.took.as_millis()).unwrap_or(i64::MAX),
        };
        or_default(self.database.add_health(&row).await);
    }

    fn apply_rule(&self, show: &str, error: Option<&EngineError>) {
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        let due = match error {
            // A show without episodes is an answer too.
            None | Some(EngineError::NoEpisodes) => {
                failures.clear();
                false
            }
            Some(error) if points_at_the_source(error) => {
                failures.retain(|(at, _)| at.elapsed() <= WINDOW);
                failures.push_back((Instant::now(), show.to_owned()));
                let shows: HashSet<_> = failures.iter().map(|(_, show)| show).collect();
                // Once it is up, only a success takes it down.
                *self.banner.borrow() || (failures.len() >= FAILURES && shows.len() >= SHOWS)
            }
            Some(_) => return,
        };
        self.banner
            .send_if_modified(|banner| std::mem::replace(banner, due) != due);
    }
}

fn points_at_the_source(error: &EngineError) -> bool {
    matches!(
        error,
        EngineError::ParseFailed { .. }
            | EngineError::NoValidSources
            | EngineError::HttpStatus { .. }
            | EngineError::UpstreamFailed { .. }
    )
}
