// SPDX-License-Identifier: GPL-3.0-or-later

//! What a search by title brings from AniList, and what several parts of the catalog share when
//! they ask it.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use moonreel_common::ids::{AnilistId, LocalId, SourceRef, SourceRefKind, SourceShow};
use moonreel_common::time::unix_now;
use moonreel_storage::StorageError;
use tokio::time::{Instant, timeout_at};

use crate::anilist::{AnilistClient, Priority, ShowsById};
use crate::shows::LIST_LIFETIME;
use crate::{Catalog, CatalogError, ShowInfo};

/// How long the results wait for AniList before they are shown without it.
pub(crate) const RESULTS_WAIT: Duration = Duration::from_secs(10);

/// The IDs AniList has no show for that may be shown, and whether that is because it is flagged as
/// adult. Kept as long as what a list shows, so that they are not asked about in every search.
#[derive(Debug, Default)]
pub(crate) struct Missing(Mutex<HashMap<AnilistId, (Instant, bool)>>);

impl Missing {
    fn entries(&self) -> MutexGuard<'_, HashMap<AnilistId, (Instant, bool)>> {
        let mut entries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|_, (since, _)| since.elapsed() < LIST_LIFETIME);
        entries
    }

    pub(crate) fn is_adult(&self, id: AnilistId) -> Option<bool> {
        self.entries().get(&id).map(|(_, adult)| *adult)
    }

    pub(crate) fn learn(&self, asked: &[AnilistId], found: &ShowsById) {
        let now = Instant::now();
        let mut entries = self.entries();
        for id in asked {
            if found.shows.iter().any(|show| show.anilist_id == *id) {
                entries.remove(id);
            } else {
                entries.insert(*id, (now, found.adult.contains(id)));
            }
        }
    }
}

/// A failure of the cache costs what is cached, not the answer.
pub(crate) fn or_default<T: Default>(result: Result<T, StorageError>) -> T {
    result.unwrap_or_else(|error| {
        tracing::warn!(%error, "the catalog could not use the database");
        T::default()
    })
}

/// A result without an AniList ID, as it is stored.
pub(crate) fn unmatched_result(source_ref: SourceRef, id: LocalId) -> SourceShow {
    let title = match &source_ref.kind {
        SourceRefKind::Fallback { title, .. } => title.clone(),
        SourceRefKind::Bridge { .. } => String::new(),
    };
    SourceShow {
        source_ref,
        title,
        anilist_id: None,
        local_id: Some(id),
        mal_id: None,
    }
}

impl Catalog {
    /// Gives up after `wait`, and as soon as AniList asks for a pause that lasts longer. What is
    /// asked has to use the client it is given.
    pub(crate) async fn within<T>(
        &self,
        wait: Duration,
        ask: impl AsyncFnOnce(AnilistClient) -> Result<T, CatalogError>,
    ) -> Result<T, CatalogError> {
        let deadline = Instant::now() + wait;
        let answer = timeout_at(deadline, ask(self.anilist.until(deadline))).await;
        answer.unwrap_or_else(|_| Err(CatalogError::Network("no answer in time".into())))
    }

    /// The shows AniList finds for a title the user typed, best first.
    pub async fn search_metadata(&self, title: &str) -> Result<Vec<ShowInfo>, CatalogError> {
        let title = title.trim();
        if title.is_empty() {
            return Ok(Vec::new());
        }
        let titles = [title.to_owned()];
        let asking = self.within(RESULTS_WAIT, async |anilist| {
            anilist.by_titles(&titles, Priority::Visible).await
        });
        let found = asking.await?;
        let shows: Vec<_> = found.into_iter().flatten().collect();
        // The one that is chosen is needed right after.
        or_default(self.database.put_listed_shows(&shows, unix_now()).await);
        Ok(shows.into_iter().map(ShowInfo::from).collect())
    }
}
