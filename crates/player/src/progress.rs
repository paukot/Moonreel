// SPDX-License-Identifier: GPL-3.0-or-later

//! What a session reads from the database and the settings, and what it writes there.

use std::sync::Arc;

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::settings::{Backend, Settings, SettingsStore};
use moonreel_storage::{
    AnicliHistory, Database, EpisodeProgress, HistoryEvent, LibraryRules, Position, StorageError,
};
use serde_json::{Value, json};

use crate::types::backend_name;

/// The time in front of one episode, from its first picture to its end.
#[derive(Debug, Clone, PartialEq)]
pub struct Sitting {
    pub anilist_id: AnilistId,
    pub episode: EpisodeNumber,
    /// As `unix_now` gave it.
    pub started_at: i64,
    /// Without the pauses.
    pub seconds_watched: f64,
    pub backend: Backend,
    /// The version it was played in.
    pub mode: Mode,
}

/// None of it can fail for the session: an episode plays on when the disk is full.
#[async_trait]
pub trait SessionStore: Send + Sync {
    fn settings(&self) -> Arc<Settings>;
    async fn progress(&self, id: AnilistId, episode: &EpisodeNumber) -> Option<EpisodeProgress>;
    /// Whether it was stored.
    async fn save_position(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        position: Position,
    ) -> bool;
    /// Marks the episode and brings the watchlist in step. False when neither changed, None when
    /// it could not be stored. A mark that the user has had forgotten since it was first made is
    /// written again, but does not put the show on the watchlist: what was removed stays removed.
    async fn mark_watched(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        mode: Mode,
        forgotten: bool,
    ) -> Option<bool>;
    /// Whether it was stored.
    async fn end_sitting(&self, sitting: Sitting) -> bool;
    async fn remember_volume(&self, volume: u8);
    async fn remember_speed(&self, speed: f64);
}

/// The real one.
pub struct Progress {
    pub database: Database,
    pub settings: Arc<SettingsStore>,
    /// ani-cli's own history, which may follow what is watched here.
    pub history: Arc<AnicliHistory>,
}

fn stored<T>(result: Result<T, StorageError>) -> Option<T> {
    result
        .inspect_err(|error| tracing::warn!(%error, "the player could not use the database"))
        .ok()
}

impl Progress {
    async fn set(&self, key: &str, value: Value) {
        stored(self.settings.set(key, &value).await);
    }
}

#[async_trait]
impl SessionStore for Progress {
    fn settings(&self) -> Arc<Settings> {
        self.settings.current()
    }

    async fn progress(&self, id: AnilistId, episode: &EpisodeNumber) -> Option<EpisodeProgress> {
        stored(self.database.episode_progress(id, episode).await).flatten()
    }

    async fn save_position(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        position: Position,
    ) -> bool {
        let saved = self
            .database
            .put_position(id, episode, position, unix_now())
            .await;
        stored(saved).is_some()
    }

    async fn mark_watched(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        mode: Mode,
        forgotten: bool,
    ) -> Option<bool> {
        let mut rules = LibraryRules::from(&*self.settings.current());
        rules.auto_add &= !forgotten;
        let marked = self
            .database
            .mark_watched(id, episode, mode, rules, unix_now())
            .await;
        let marked = stored(marked);
        // Also for a mark that was there: ani-cli's history says what was played last.
        if marked.is_some() {
            self.history
                .watched(id, std::slice::from_ref(episode))
                .await;
        }
        marked
    }

    async fn end_sitting(&self, sitting: Sitting) -> bool {
        let event = HistoryEvent {
            anilist_id: sitting.anilist_id,
            episode: sitting.episode,
            started_at: sitting.started_at,
            ended_at: unix_now(),
            seconds_watched: sitting.seconds_watched,
            backend: backend_name(sitting.backend).into(),
            was_local: false,
            mode: Some(sitting.mode),
        };
        stored(self.database.add_history_event(&event).await).is_some()
    }

    async fn remember_volume(&self, volume: u8) {
        self.set("playback.volume", json!(volume)).await;
    }

    async fn remember_speed(&self, speed: f64) {
        self.set("playback.speed", json!(speed)).await;
    }
}
