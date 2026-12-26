// SPDX-License-Identifier: GPL-3.0-or-later

//! What the show page knows about a show before anything is asked of the source.

use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber, LocalId, SourceRef, SourceRefKind};
use moonreel_engine::{EngineError, WantedShow};
use moonreel_player::rules;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::error::guarded;
use crate::state::AppState;

#[cfg(test)]
#[path = "catalog_test.rs"]
mod catalog_test;

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct CatalogShow {
    anilist_id: Option<AnilistId>,
    /// Set for a show without an AniList ID. Nothing is saved for such a show.
    local_id: Option<LocalId>,
    /// Empty when no search has named the show.
    title: String,
    source_ref: Option<SourceRef>,
    /// Those that were played, the last one first.
    episodes: Vec<CatalogEpisode>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct CatalogEpisode {
    episode: EpisodeNumber,
    position: f64,
    duration: Option<f64>,
    watched: bool,
    /// Where playing it goes on, by the rule of the player. None when there is nothing to
    /// resume.
    resume_at: Option<f64>,
}

pub async fn show(state: &AppState, wanted: WantedShow) -> Result<CatalogShow, CommandError> {
    let database = state.database()?;
    match wanted {
        WantedShow::Anilist(id) => {
            let source = database.latest_source(id).await?;
            let title = match database.show_title(id).await? {
                Some(title) => title,
                None => source
                    .as_ref()
                    .and_then(|row| row.source_title.clone())
                    .unwrap_or_default(),
            };
            let threshold = state.settings().watched_threshold;
            let episodes = database
                .show_progress(id)
                .await?
                .into_iter()
                .map(|(episode, row)| CatalogEpisode {
                    episode,
                    position: row.seconds,
                    duration: row.duration,
                    watched: row.watched,
                    resume_at: rules::resume_at(row.seconds, row.duration, threshold),
                })
                .collect();
            Ok(CatalogShow {
                anilist_id: Some(id),
                local_id: None,
                title,
                source_ref: source.and_then(|row| row.bridge().or_else(|| row.fallback())),
                episodes,
            })
        }
        WantedShow::Local(id) => {
            // Gone once a resolve has named the show. The page then searches again.
            let address = database.unmatched_show(id).await?;
            let address = address.ok_or(EngineError::ResultShifted)?;
            let title = match &address.kind {
                // A lone result has no title yet, only what was searched for.
                SourceRefKind::Fallback { query, title, .. } if title.is_empty() => query.clone(),
                SourceRefKind::Fallback { title, .. } => title.clone(),
                SourceRefKind::Bridge { .. } => String::new(),
            };
            Ok(CatalogShow {
                anilist_id: None,
                local_id: Some(id),
                title,
                source_ref: Some(address),
                episodes: Vec::new(),
            })
        }
    }
}

#[tauri::command]
pub async fn catalog_show(
    state: State<'_, AppState>,
    show: WantedShow,
) -> Result<CatalogShow, CommandError> {
    guarded(self::show(&state, show)).await
}
