// SPDX-License-Identifier: GPL-3.0-or-later

//! What a session reads from the database and the settings, and what it writes there.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::settings::{Backend, Settings, SettingsStore};
use moonreel_storage::{
    AnicliHistory, Database, EpisodeProgress, FileSubtitles, HistoryEvent, LibraryRules,
    MediaFileKind, Position, StorageError,
};
use serde_json::{Value, json};

use crate::error::PlayerError;
use crate::rules;
use crate::types::backend_name;

/// An episode that is downloaded.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LocalFile {
    pub path: String,
    /// The primary subtitle file beside it.
    pub sidecar: Option<String>,
    /// Additional sibling sidecar subtitle files beside the video (e.g. `.en.ass`, `.es.srt`).
    pub extra_sidecars: Vec<String>,
    pub has_subtitles: bool,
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
    /// The downloaded file of the episode in this version. When it turns out to be gone, that is
    /// an error once; from then on the episode counts as not downloaded.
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
    /// What is known without a connection of the episodes around this one, which is downloaded.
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
        mode: Mode,
    ) -> Result<Option<LocalFile>, PlayerError> {
        // Check local-first scanned library files first (docs/04-local-library.md).
        if let Some(files) = stored(self.database.local_files_for_show(id).await)
            && let Some(matched) = files.into_iter().find(|f| {
                f.episode.as_ref() == Some(episode)
                    || (f.kind == MediaFileKind::Movie && episode.0 == "1")
            })
        {
            return resolve_local_media(&self.database, matched).await;
        }

        let known = self.database.downloaded_file(id, episode, mode).await;
        let Some(known) = stored(known).flatten() else {
            return Ok(None);
        };
        let path = Path::new(&known.file.path);
        let size = size_of(path).await;
        if known.missing == size.is_some() {
            let marked = stored(self.database.set_file_found(known.id, size).await);
            // Without the mark the error would come back every time, and the episode never play.
            if size.is_none() && marked.is_some() {
                return Err(PlayerError::FileMissing);
            }
        }
        if size.is_none() {
            return Ok(None);
        }
        let sidecar = match &known.file.sidecar {
            Some(name) => {
                let beside = path.with_file_name(name);
                let is_there = size_of(&beside).await.is_some();
                is_there.then(|| beside.to_string_lossy().into_owned())
            }
            None => None,
        };
        let has_subtitles = match known.file.subtitles {
            FileSubtitles::Embedded => true,
            FileSubtitles::Sidecar => sidecar.is_some(),
            FileSubtitles::None => false,
        };
        Ok(Some(LocalFile {
            path: known.file.path,
            sidecar,
            extra_sidecars: Vec::new(),
            has_subtitles,
            quality: known.file.quality.unwrap_or_default(),
            length: known.file.incomplete.map(|incomplete| incomplete.found_s),
            is_back: known.missing,
        }))
    }

    async fn known_episodes(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> Vec<EpisodeNumber> {
        if let Some(local) = stored(self.database.local_files_for_show(id).await) {
            let mut eps: Vec<EpisodeNumber> = local
                .into_iter()
                .filter(|f| f.kind != MediaFileKind::Extra)
                .filter_map(|f| {
                    f.episode.or_else(|| {
                        (f.kind == MediaFileKind::Movie).then(|| EpisodeNumber("1".into()))
                    })
                })
                .collect();
            eps.dedup();
            if !eps.is_empty() {
                return eps;
            }
        }
        let list = stored(self.database.last_known_episodes(id, mode).await).unwrap_or_default();
        if list.contains(episode) {
            return list;
        }
        let files = stored(self.database.download_files(Some(id)).await).unwrap_or_default();
        let there: Vec<_> = files
            .into_iter()
            .filter(|known| known.file.mode == mode && !known.missing)
            .map(|known| known.file.episode)
            .collect();
        rules::run_around(&there, episode)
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
