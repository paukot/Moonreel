// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding a show again when its stored address does not work in this engine mode, or no
//! longer (docs/04-engine-ani-cli.md, An address of the other mode).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use moonreel_common::ids::{AnilistId, SourceRef, SourceRefKind, SourceShow};
use tokio::sync::OwnedMutexGuard;
use tokio::time::Instant;

use crate::error::EngineError;
use crate::exact_match::normalise;
use crate::types::EngineMode;

#[cfg(test)]
#[path = "source_ref_test.rs"]
mod source_ref_test;

const SEARCHES: usize = 3;
const PER: Duration = Duration::from_secs(60 * 60);

pub(crate) fn fits(address: &SourceRef, provider: &str, mode: EngineMode) -> bool {
    address.provider == provider
        && matches!(
            (&address.kind, mode),
            (SourceRefKind::Bridge { .. }, EngineMode::Bridge)
                | (SourceRefKind::Fallback { .. }, EngineMode::Fallback)
        )
}

/// The wanted show among the results of a search for its title: the one with its AniList ID,
/// or the only one with its title. Two shows of one title cannot be told apart by it.
pub(crate) fn pick(shows: &[SourceShow], id: Option<AnilistId>, title: &str) -> Option<SourceShow> {
    if id.is_some()
        && let Some(show) = shows.iter().find(|show| show.anilist_id == id)
    {
        return Some(show.clone());
    }
    let wanted = normalise(title);
    let mut same = shows.iter().filter(|show| {
        let may_be = id.is_none() || show.anilist_id.is_none();
        may_be && normalise(&show.title) == wanted
    });
    same.next().filter(|_| same.next().is_none()).cloned()
}

/// A show the source has named where another one was looked for.
#[derive(Debug, Clone)]
pub(crate) struct Other {
    pub id: AnilistId,
    pub title: String,
    /// The search that led to it, when asking it again would give the same.
    pub query: Option<String>,
}

impl Other {
    /// Where the show can be told among results without an ID: by its title, as long as no
    /// other result has it. Then it is not the wanted one.
    pub fn find<'a>(&self, shows: &'a mut [SourceShow]) -> Option<&'a mut SourceShow> {
        if shows.iter().any(|show| show.anilist_id == Some(self.id)) {
            return None;
        }
        let title = normalise(&self.title);
        let mut same = shows
            .iter_mut()
            .filter(|show| show.anilist_id.is_none() && normalise(&show.title) == title);
        let first = same.next()?;
        same.next().is_none().then_some(first)
    }
}

/// Whether the result came alone: the script then shows no menu, so its title is not known and
/// what stands for it is the query.
pub(crate) fn came_alone(show: &SourceShow) -> bool {
    matches!(&show.source_ref.kind, SourceRefKind::Fallback { title, .. } if title.is_empty())
}

/// Whether a run failed before the source had anything to do with it. The limit protects the
/// source, so such a search does not count.
pub(crate) fn never_got_there(error: &EngineError) -> bool {
    matches!(
        error,
        EngineError::NoPack
            | EngineError::PackInvalid { .. }
            | EngineError::RuntimeMissing { .. }
            | EngineError::DependencyMissing { .. }
            | EngineError::Network { .. }
            | EngineError::Cancelled
            | EngineError::Internal { .. }
    )
}

/// At most three searches per show and hour, and one caller at a time that makes them.
#[derive(Default)]
pub(crate) struct Lookups {
    made: Mutex<HashMap<String, Vec<Instant>>>,
    running: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

impl Lookups {
    /// Waits until nobody else looks for `show`.
    pub async fn turn(&self, show: &str) -> OwnedMutexGuard<()> {
        let lock = {
            let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
            // Held only by this map: nobody looks for that show any more.
            running.retain(|_, lock| Arc::strong_count(lock) > 1);
            running.entry(show.to_owned()).or_default().clone()
        };
        lock.lock_owned().await
    }

    /// Counts one more search for `show`, or refuses it.
    pub fn allow(&self, show: &str) -> bool {
        let mut lookups = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        lookups.retain(|_, times| {
            times.retain(|time| time.elapsed() < PER);
            !times.is_empty()
        });
        let times = lookups.entry(show.to_owned()).or_default();
        let allowed = times.len() < SEARCHES;
        if allowed {
            times.push(Instant::now());
        }
        allowed
    }

    /// Takes the last search for `show` back.
    pub fn give_back(&self, show: &str) {
        let mut lookups = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(times) = lookups.get_mut(show) {
            times.pop();
        }
    }
}
