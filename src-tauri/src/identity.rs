// SPDX-License-Identifier: GPL-3.0-or-later
//! Joins the modules that know a show by its AniList ID: the player asks the catalog for skip
//! times, episode lengths and posters, and the catalog notifies the player and UI when a show
//! is re-matched.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock, Weak};

use moonreel_catalog::{Catalog, Moves};
use moonreel_common::ids::{AnilistId, EpisodeNumber, WantedShow};
use moonreel_player::{Player, ShowExtras};
use moonreel_storage::StoredSegment;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

use crate::events::{LIBRARY_CHANGED_EVENT, LibraryChanged};

/// What the page has to be told.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Library(AnilistId),
}

pub type Changes = mpsc::UnboundedReceiver<Change>;

pub struct Identity {
    catalog: Arc<Catalog>,
    player: OnceLock<Weak<Player>>,
    changes: mpsc::UnboundedSender<Change>,
}

impl Identity {
    pub fn new(catalog: Arc<Catalog>) -> (Arc<Self>, Changes) {
        let (changes, told) = mpsc::unbounded_channel();
        let identity = Self {
            catalog,
            player: OnceLock::new(),
            changes,
        };
        (Arc::new(identity), told)
    }

    pub fn join(&self, player: &Arc<Player>) {
        // Only ever called once, at startup.
        let _ = self.player.set(Arc::downgrade(player));
    }

    fn tell(&self, change: Change) {
        // Nobody listens any more when the app ends.
        let _ = self.changes.send(change);
    }
}

#[async_trait::async_trait]
impl ShowExtras for Identity {
    async fn skip_times(
        &self,
        show: AnilistId,
        episode: &EpisodeNumber,
        duration: Option<f64>,
    ) -> Vec<StoredSegment> {
        self.catalog.skip_segments(show, episode, duration).await
    }

    async fn episode_length(&self, show: AnilistId) -> Option<f64> {
        let minutes = self.catalog.episode_minutes(show).await?;
        Some(f64::from(minutes) * 60.0)
    }

    async fn poster(&self, show: AnilistId) -> Option<PathBuf> {
        self.catalog.poster_file(show).await
    }
}

impl Moves for Identity {
    async fn moving(&self, from: WantedShow, to: AnilistId, title: Option<String>) {
        let player = self.player.get().and_then(Weak::upgrade);
        if let Some(player) = player {
            player.moved(from, to, title).await;
        }
    }

    fn moved(&self, shows: &[AnilistId], _replaced: Option<AnilistId>) {
        shows.iter().for_each(|id| self.tell(Change::Library(*id)));
    }

    fn readdressed(&self, _show: AnilistId) {}
}

pub fn forward_events(app: &AppHandle, mut changes: Changes) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(change) = changes.recv().await {
            // An event that cannot be sent has no page to reach.
            let Change::Library(anilist_id) = change;
            let changed = LibraryChanged {
                anilist_id: Some(anilist_id),
                finished: false,
            };
            let _ = app.emit(LIBRARY_CHANGED_EVENT, changed);
        }
    });
}
