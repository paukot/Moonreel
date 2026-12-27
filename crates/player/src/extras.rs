// SPDX-License-Identifier: GPL-3.0-or-later

//! What a session asks about its show beyond the engine and the database. The catalog knows it,
//! which the host hands in.

use std::path::PathBuf;

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_storage::StoredSegment;

/// None of it can fail for a session, and playback never waits for it.
#[async_trait]
pub trait ShowExtras: Send + Sync {
    /// What AniSkip has for the episode, empty when it has nothing or cannot be asked. With
    /// the `duration` of the file, in seconds, times of that cut where there are any.
    async fn skip_times(
        &self,
        show: AnilistId,
        episode: &EpisodeNumber,
        duration: Option<f64>,
    ) -> Vec<StoredSegment>;

    /// How long an episode of the show usually runs, in seconds. From what is kept of the show:
    /// nothing is asked of anyone.
    async fn episode_length(&self, show: AnilistId) -> Option<f64>;

    /// The cached file of the show's poster.
    async fn poster(&self, show: AnilistId) -> Option<PathBuf>;
}
