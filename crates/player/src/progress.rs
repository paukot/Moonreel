// SPDX-License-Identifier: GPL-3.0-or-later

//! What a session reads from the database and the settings, and what it writes there.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::settings::{Backend, Settings, SettingsStore};
use moonreel_storage::{
    Database, EpisodeProgress, HistoryEvent, LibraryRules, Marked, MediaFileKind, Position,
    ShowPlayback, StorageError,
};
use serde_json::{Value, json};

use crate::error::PlayerError;
use crate::types::backend_name;

/// A file of the user's library that an episode is played from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LocalFile {
    pub path: String,
    /// The primary subtitle file beside it.
    pub sidecar: Option<String>,
    /// Additional sibling sidecar subtitle files beside the video (e.g. `.en.ass`, `.es.srt`).
    pub extra_sidecars: Vec<String>,
    pub has_subtitles: bool,
    /// An opening, a trailer: no episode of the show, whatever number it is played under.
    pub is_extra: bool,
    /// As the source wrote it, or empty.
    pub quality: String,
    /// In seconds. Only known of a file that was kept although it is too short.
    pub length: Option<f64>,
    /// It counted as gone until now.
    pub is_back: bool,
}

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
    pub was_local: bool,
}

/// None of it can fail for the session: an episode plays on when the disk is full.
#[async_trait]
pub trait SessionStore: Send + Sync {
    fn settings(&self) -> Arc<Settings>;
    async fn progress(&self, id: AnilistId, episode: &EpisodeNumber) -> Option<EpisodeProgress>;
    /// The file of the episode in the library of the user.
    async fn local_file(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> Result<Option<LocalFile>, PlayerError>;
    /// Exact local library file by database ID (for episode variants, extras, and unmatched files).
    async fn local_file_by_id(&self, _file_id: i64) -> Result<Option<LocalFile>, PlayerError> {
        Ok(None)
    }
    /// The episodes of the show that the library of the user has files of.
    async fn known_episodes(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> Vec<EpisodeNumber>;
    /// Whether it was stored.
    async fn save_position(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        position: Position,
    ) -> bool;
    /// Marks the episode and brings the watchlist in step. None when it could not be stored. A mark that the user has had forgotten since it was first made is
    /// written again, but does not put the show on the watchlist: what was removed stays removed.
    async fn mark_watched(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        mode: Mode,
        forgotten: bool,
    ) -> Option<Marked>;
    /// Whether it was stored.
    async fn end_sitting(&self, sitting: Sitting) -> bool;
    async fn remember_volume(&self, volume: u8);
    async fn remember_speed(&self, speed: f64);
    /// How the user plays this show.
    async fn show_playback(&self, id: AnilistId) -> ShowPlayback;
    async fn keep_show_playback(&self, id: AnilistId, playback: &ShowPlayback);
}

/// The real one.
pub struct Progress {
    pub database: Database,
    pub settings: Arc<SettingsStore>,
}

fn stored<T>(result: Result<T, StorageError>) -> Option<T> {
    result
        .inspect_err(|error| tracing::warn!(%error, "the player could not use the database"))
        .ok()
}

async fn size_of(path: &Path) -> Option<u64> {
    let found = tokio::fs::metadata(path).await.ok()?;
    found.is_file().then_some(found.len())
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

    async fn local_file_by_id(&self, file_id: i64) -> Result<Option<LocalFile>, PlayerError> {
        let Some(matched) = stored(self.database.local_file_by_id(file_id).await).flatten() else {
            return Ok(None);
        };
        resolve_local_media(&self.database, matched).await
    }

    async fn local_file(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        _mode: Mode,
    ) -> Result<Option<LocalFile>, PlayerError> {
        // Check local-first scanned library files first (docs/04-local-library.md).
        if let Some(files) = stored(self.database.local_files_for_show(id).await)
            && let Some(matched) = files.into_iter().find(|f| {
                f.kind != MediaFileKind::Extra
                    && (f.episode.as_ref() == Some(episode)
                        || (f.kind == MediaFileKind::Movie && episode.0 == "1"))
            })
        {
            return resolve_local_media(&self.database, matched).await;
        }
        Ok(None)
    }

    async fn known_episodes(
        &self,
        id: AnilistId,
        _episode: &EpisodeNumber,
        _mode: Mode,
    ) -> Vec<EpisodeNumber> {
        let local = stored(self.database.local_files_for_show(id).await).unwrap_or_default();
        let mut eps: Vec<EpisodeNumber> = local
            .into_iter()
            .filter(|f| f.kind != MediaFileKind::Extra)
            .filter_map(|f| {
                f.episode
                    .or_else(|| (f.kind == MediaFileKind::Movie).then(|| EpisodeNumber("1".into())))
            })
            .collect();
        eps.dedup();
        eps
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
    ) -> Option<Marked> {
        let mut rules = LibraryRules::from(&*self.settings.current());
        rules.auto_add &= !forgotten;
        let marked = self
            .database
            .mark_watched(id, episode, mode, rules, unix_now())
            .await;
        stored(marked)
    }

    async fn end_sitting(&self, sitting: Sitting) -> bool {
        let event = HistoryEvent {
            anilist_id: sitting.anilist_id,
            episode: sitting.episode,
            started_at: sitting.started_at,
            ended_at: unix_now(),
            seconds_watched: sitting.seconds_watched,
            backend: backend_name(sitting.backend).into(),
            was_local: sitting.was_local,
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

    async fn show_playback(&self, id: AnilistId) -> ShowPlayback {
        let kept = stored(self.database.show_playback(id).await).flatten();
        kept.unwrap_or_default()
    }

    async fn keep_show_playback(&self, id: AnilistId, playback: &ShowPlayback) {
        let kept = self.database.put_show_playback(id, playback, unix_now());
        stored(kept.await);
    }
}

async fn resolve_local_media(
    database: &Database,
    matched: moonreel_storage::LocalMediaFile,
) -> Result<Option<LocalFile>, PlayerError> {
    let path = Path::new(&matched.path);
    if size_of(path).await.is_none() {
        let _ = database.mark_local_file_missing(matched.id, true).await;
        return Err(PlayerError::FileMissing);
    }
    let primary = match &matched.sidecar_path {
        Some(sub) if size_of(Path::new(sub)).await.is_some() => Some(sub.clone()),
        _ => None,
    };
    let siblings = discover_sibling_sidecars(path, primary.as_deref()).await;
    let (sidecar, extra_sidecars) = match primary {
        Some(first) => (Some(first), siblings),
        None => {
            let mut iter = siblings.into_iter();
            (iter.next(), iter.collect())
        }
    };
    Ok(Some(LocalFile {
        path: matched.path,
        has_subtitles: true,
        is_extra: matched.kind == MediaFileKind::Extra,
        sidecar,
        extra_sidecars,
        quality: matched.resolution.unwrap_or_default(),
        length: None,
        is_back: false,
    }))
}

/// Discovers every sibling subtitle file (`.ass`, `.ssa`, `.srt`, `.vtt`) whose stem matches
/// the video's stem or starts with `<stem>.`, excluding `already_included`.
async fn discover_sibling_sidecars(video: &Path, already_included: Option<&str>) -> Vec<String> {
    let Some(dir) = video.parent() else {
        return Vec::new();
    };
    let Some(stem) = video.file_stem().and_then(|s| s.to_str()) else {
        return Vec::new();
    };
    let prefix = format!("{stem}.");
    let mut entries = match tokio::fs::read_dir(dir).await {
        Ok(rd) => rd,
        Err(_) => return Vec::new(),
    };
    let mut found = Vec::new();
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !matches!(
            ext.to_ascii_lowercase().as_str(),
            "ass" | "ssa" | "srt" | "vtt"
        ) {
            continue;
        }
        let Some(sub_stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if sub_stem == stem || sub_stem.starts_with(&prefix) {
            let path_str = path.to_string_lossy().into_owned();
            if already_included != Some(path_str.as_str()) {
                found.push(path_str);
            }
        }
    }
    found.sort();
    found
}
