// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding a show again when its stored address does not work in this engine mode, or no
//! longer (docs/04-engine-ani-cli.md, An address of the other mode).

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use moonreel_common::ids::{AnilistId, SourceRef, SourceRefKind, SourceShow};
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
pub(crate) fn pick(
    shows: Vec<SourceShow>,
    id: Option<AnilistId>,
    title: &str,
) -> Option<SourceShow> {
    if id.is_some()
        && let Some(show) = shows.iter().find(|show| show.anilist_id == id)
    {
        return Some(show.clone());
    }
    let wanted = normalise(title);
    let mut same = shows.into_iter().filter(|show| {
        let may_be = id.is_none() || show.anilist_id.is_none();
        may_be && normalise(&show.title) == wanted
    });
    same.next().filter(|_| same.next().is_none())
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

/// At most three searches per show and hour.
#[derive(Default)]
pub(crate) struct Lookups(Mutex<HashMap<String, Vec<Instant>>>);

impl Lookups {
    /// Counts one more search for `show`, or refuses it.
    pub fn allow(&self, show: &str) -> bool {
        let mut lookups = self.0.lock().unwrap_or_else(PoisonError::into_inner);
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
        let mut lookups = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(times) = lookups.get_mut(show) {
            times.pop();
        }
    }
}
