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
    /// Those that no later success speaks against, oldest first. In memory: a new start begins
    /// anew.
    failures: Mutex<VecDeque<Failure>>,
    banner: watch::Sender<bool>,
}

struct Failure {
    at: Instant,
    /// A success says something about the steps up to its own. Searches can go on working while
    /// no link does.
    operation: Operation,
    show: String,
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

    /// The source has just worked with the pack that runs from now on.
    pub fn clear(&self) {
        self.apply_rule(Operation::Resolve, "", None);
    }

    pub async fn record(&self, entry: Entry<'_>) {
        if !entry.repeats {
            self.apply_rule(entry.operation, &show_key(entry.show), entry.error);
        }
        self.log(entry).await;
    }

    /// Only the row: what a pack that is not in use does says nothing about the one that is. Nor does a
    /// cancelled operation say anything, which gets no row at all.
    pub async fn log(&self, entry: Entry<'_>) {
        if entry.error == Some(&EngineError::Cancelled) {
            return;
        }
        let row = HealthRow {
            at: unix_now(),
            op: entry.operation.name().into(),
            pack_id: entry.pack.into(),
            mode: match entry.mode {
                EngineMode::Bridge => "bridge",
                EngineMode::Fallback => "fallback",
            }
            .into(),
            outcome: entry.error.map_or("ok", EngineError::code).into(),
            show_key: Some(show_key(entry.show)),
            duration_ms: i64::try_from(entry.took.as_millis()).unwrap_or(i64::MAX),
        };
        or_default(self.database.add_health(&row).await);
    }

    fn apply_rule(&self, operation: Operation, show: &str, error: Option<&EngineError>) {
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        let was_due = *self.banner.borrow();
        let due = match error {
            // A show without episodes is an answer too.
            None | Some(EngineError::NoEpisodes) => {
                failures.retain(|failure| failure.operation > operation);
                was_due && !failures.is_empty()
            }
            Some(error) if points_at_the_source(error) => {
                failures.retain(|failure| failure.at.elapsed() <= WINDOW);
                failures.push_back(Failure {
                    at: Instant::now(),
                    operation,
                    show: show.to_owned(),
                });
                let shows: HashSet<_> = failures.iter().map(|failure| &failure.show).collect();
                // Once it is up, only a success takes it down.
                was_due || (failures.len() >= FAILURES && shows.len() >= SHOWS)
            }
            Some(_) => return,
        };
        self.banner
            .send_if_modified(|banner| std::mem::replace(banner, due) != due);
    }
}

/// Neither a title nor an ID has a place in the log.
fn show_key(show: &str) -> String {
    hex::encode(&Sha256::digest(show)[..8])
}

/// A source that is only down says nothing about the pack, and no other pack would help.
fn points_at_the_source(error: &EngineError) -> bool {
    matches!(
        error,
        EngineError::ParseFailed { .. }
            | EngineError::NoValidSources
            | EngineError::HttpStatus { .. }
            | EngineError::UpstreamFailed { .. }
    ) && !error.is_outage()
}
