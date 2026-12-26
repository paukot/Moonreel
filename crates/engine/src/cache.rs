// SPDX-License-Identifier: GPL-3.0-or-later

//! What is kept so that the source is asked less often (docs/04-engine-ani-cli.md, Caching).
//! Episode lists of shows with an AniList ID are in the database as well.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, SourceRef, SourceShow};
use tokio::time::Instant;

use crate::types::EngineMode;

#[cfg(test)]
#[path = "cache_test.rs"]
mod cache_test;

const SEARCHES_KEPT: Duration = Duration::from_secs(10 * 60);
pub(crate) const EPISODES_KEPT: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct SearchKey {
    pub provider: String,
    pub engine_mode: EngineMode,
    pub query: String,
    /// None where sub and dub give the same.
    pub mode: Option<Mode>,
}

/// A show as far as it is known.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum ShowKey {
    Anilist(AnilistId, String),
    Unmatched(SourceRef),
}

#[derive(Default)]
pub(crate) struct Cache {
    /// Before the exact-match filter and without local IDs.
    searches: Timed<SearchKey, Vec<SourceShow>>,
    episodes: Timed<(ShowKey, Option<Mode>), Vec<EpisodeNumber>>,
}

impl Cache {
    pub fn search(&self, key: &SearchKey) -> Option<Vec<SourceShow>> {
        self.searches.get(key, SEARCHES_KEPT)
    }

    pub fn put_search(&self, key: SearchKey, shows: Vec<SourceShow>) {
        self.searches.put(key, shows, SEARCHES_KEPT);
    }

    pub fn forget_search(&self, query: &str) {
        self.searches.forget(|key| key.query == query);
    }

    pub fn episodes(&self, show: &ShowKey, mode: Option<Mode>) -> Option<Vec<EpisodeNumber>> {
        self.episodes.get(&(show.clone(), mode), EPISODES_KEPT)
    }

    pub fn put_episodes(&self, show: ShowKey, mode: Option<Mode>, episodes: Vec<EpisodeNumber>) {
        self.episodes.put((show, mode), episodes, EPISODES_KEPT);
    }

    pub fn forget_episodes(&self, show: &ShowKey) {
        self.episodes.forget(|(known, _)| known == show);
    }

    /// Of a show with an AniList ID, whatever its provider.
    pub fn forget_show(&self, id: AnilistId) {
        self.episodes
            .forget(|(known, _)| matches!(known, ShowKey::Anilist(known, _) if *known == id));
    }

    /// For another pack.
    pub fn clear(&self) {
        self.searches.forget(|_| true);
        self.episodes.forget(|_| true);
    }
}

struct Timed<K, V>(Mutex<HashMap<K, (Instant, V)>>);

impl<K, V> Default for Timed<K, V> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<K: Eq + Hash, V: Clone> Timed<K, V> {
    fn entries(&self) -> std::sync::MutexGuard<'_, HashMap<K, (Instant, V)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn get(&self, key: &K, kept: Duration) -> Option<V> {
        let entries = self.entries();
        let (since, value) = entries.get(key)?;
        (since.elapsed() < kept).then(|| value.clone())
    }

    fn put(&self, key: K, value: V, kept: Duration) {
        let mut entries = self.entries();
        entries.retain(|_, (since, _)| since.elapsed() < kept);
        entries.insert(key, (Instant::now(), value));
    }

    fn forget(&self, which: impl Fn(&K) -> bool) {
        self.entries().retain(|key, _| !which(key));
    }
}
