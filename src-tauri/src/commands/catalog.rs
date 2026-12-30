// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pages know about shows before anything is asked of the source.

use moonreel_catalog::anilist::Priority;
use moonreel_catalog::{
    CatalogHome, CatalogRow, CatalogSchedule, CatalogTaste, CharacterPage, Filters, HomeLocal,
    LibraryState, Rematch, RowId, ShowInfo, StaffPage, StudioPage, VoicedCharacter, WorksSort,
};
use moonreel_common::error::CommandError;
use moonreel_common::ids::{
    AnilistId, EpisodeNumber, LocalId, SourceRef, SourceRefKind, WantedShow,
};
use moonreel_player::rules;
use serde::{Deserialize, Serialize};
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
    /// What the source calls the show, for "Wrong show?".
    source_title: Option<String>,
    source_ref: Option<SourceRef>,
    /// Those that were played, the last one first.
    episodes: Vec<CatalogEpisode>,
    /// What AniList says. None until it has been asked.
    info: Option<ShowInfo>,
    /// None for a show that is on no list.
    library: Option<LibraryState>,
    /// Whether what was recorded here goes along to another entry, or stays (G57).
    moves_along: bool,
    /// The AniList entry was guessed and should be looked at.
    needs_check: bool,
    fetched_at: Option<i64>,
    /// Asking with `refresh` is due.
    stale: bool,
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

/// Which half of Home is asked for. They fail apart: AniList being away must not take
/// Continue watching with it.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum HomePart {
    Local,
    Listings,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
#[serde(untagged)]
pub enum Home {
    Local(HomeLocal),
    Listings(CatalogHome),
}

/// From the database. With `refresh`, AniList is asked first for the old lists.
pub async fn home(state: &AppState, part: HomePart, refresh: bool) -> Result<Home, CommandError> {
    let catalog = state.catalog()?;
    Ok(match part {
        HomePart::Local => Home::Local(catalog.local_home().await?),
        HomePart::Listings => {
            if refresh {
                catalog.refresh_home().await?;
            }
            Home::Listings(catalog.home().await?)
        }
    })
}

/// From the database. With `refresh`, AniList is asked first for what is old.
pub async fn show(
    state: &AppState,
    wanted: WantedShow,
    refresh: bool,
) -> Result<CatalogShow, CommandError> {
    let database = state.database()?;
    match wanted {
        WantedShow::Anilist(id) => {
            let catalog = state.catalog()?;
            if refresh {
                catalog.refresh_show(id).await?;
            }
            let cached = catalog.show(id).await?;
            let settings = state.settings();
            let source = database.latest_source(id).await?;
            let title = catalog.stored_title(id).await?;
            let threshold = settings.watched_threshold;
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
            let library = database.library_entry(id).await?.map(LibraryState::from);
            Ok(CatalogShow {
                anilist_id: Some(id),
                local_id: None,
                title,
                source_title: source.as_ref().and_then(|row| row.source_title.clone()),
                needs_check: source.as_ref().is_some_and(|row| row.needs_check),
                source_ref: source.and_then(|row| row.bridge().or_else(|| row.fallback())),
                episodes,
                library,
                moves_along: database.moves_along(id).await?,
                info: cached.info,
                fetched_at: cached.fetched_at,
                stale: cached.stale,
            })
        }
        WantedShow::Local(id) => {
            let address = database.unmatched_show(id).await?;
            let address = address.ok_or_else(|| CommandError::new("catalog.not_found"))?;
            let title = match &address.kind {
                // A lone result has no title yet, only what was searched for.
                SourceRefKind::Fallback { query, title, .. } if title.is_empty() => query.clone(),
                SourceRefKind::Fallback { title, .. } => title.clone(),
                SourceRefKind::Bridge { .. } => String::new(),
            };
            Ok(CatalogShow {
                anilist_id: None,
                local_id: Some(id),
                source_title: match &address.kind {
                    SourceRefKind::Fallback { title, .. } if !title.is_empty() => {
                        Some(title.clone())
                    }
                    _ => None,
                },
                title,
                source_ref: Some(address),
                episodes: Vec::new(),
                // AniList is asked about a show by its ID only.
                info: None,
                library: None,
                moves_along: false,
                needs_check: false,
                fetched_at: None,
                stale: false,
            })
        }
    }
}

pub async fn rematch(
    state: &AppState,
    show: WantedShow,
    to: Rematch,
) -> Result<WantedShow, CommandError> {
    let identity = state.identity()?;
    Ok(state.catalog()?.rematch(show, to, identity).await?)
}

#[tauri::command]
pub async fn catalog_show(
    state: State<'_, AppState>,
    show: WantedShow,
    refresh: Option<bool>,
) -> Result<CatalogShow, CommandError> {
    guarded(self::show(&state, show, refresh.unwrap_or(false))).await
}

/// Home: with `local` what is on this computer, with `listings` the trending and season lists.
#[tauri::command]
pub async fn catalog_home(
    state: State<'_, AppState>,
    part: HomePart,
    refresh: Option<bool>,
) -> Result<Home, CommandError> {
    guarded(home(&state, part, refresh.unwrap_or(false))).await
}

/// These rows of Home, as they are known. With `refresh`, AniList is asked first for the old ones,
/// and with `background` after everything else that waits for it.
#[tauri::command]
pub async fn catalog_rows(
    state: State<'_, AppState>,
    ids: Vec<RowId>,
    refresh: Option<bool>,
    background: Option<bool>,
) -> Result<Vec<CatalogRow>, CommandError> {
    guarded(async {
        let catalog = state.catalog()?;
        if refresh.unwrap_or(false) {
            let priority = match background {
                Some(true) => Priority::Background,
                _ => Priority::Visible,
            };
            catalog.refresh_rows(&ids, priority).await?;
        }
        Ok(catalog.rows(&ids).await?)
    })
    .await
}

/// Which shows and genres the rows about the user's taste can be of.
#[tauri::command]
pub async fn catalog_taste(state: State<'_, AppState>) -> Result<CatalogTaste, CommandError> {
    guarded(async { Ok(state.catalog()?.taste().await?) }).await
}

/// What airs from one time until before another, both Unix seconds, a week at most.
#[tauri::command]
pub async fn catalog_schedule(
    state: State<'_, AppState>,
    from: i64,
    to: i64,
) -> Result<CatalogSchedule, CommandError> {
    guarded(async { Ok(state.catalog()?.schedule(from, to).await?) }).await
}

/// The genres and tags `catalog_discover` takes.
#[tauri::command]
pub async fn catalog_filters(state: State<'_, AppState>) -> Result<Filters, CommandError> {
    guarded(async { Ok(state.catalog()?.filters().await?) }).await
}

#[tauri::command]
pub async fn catalog_studio(
    state: State<'_, AppState>,
    id: u32,
    page: Option<u32>,
    sort: Option<WorksSort>,
) -> Result<StudioPage, CommandError> {
    let (page, sort) = (page.unwrap_or(1), sort.unwrap_or_default());
    guarded(async { Ok(state.catalog()?.studio(id, page, sort).await?) }).await
}

#[tauri::command]
pub async fn catalog_staff(
    state: State<'_, AppState>,
    id: u32,
    page: Option<u32>,
    sort: Option<WorksSort>,
) -> Result<StaffPage, CommandError> {
    let (page, sort) = (page.unwrap_or(1), sort.unwrap_or_default());
    guarded(async { Ok(state.catalog()?.staff(id, page, sort).await?) }).await
}

#[tauri::command]
pub async fn catalog_character(
    state: State<'_, AppState>,
    id: u32,
    page: Option<u32>,
    sort: Option<WorksSort>,
) -> Result<CharacterPage, CommandError> {
    let (page, sort) = (page.unwrap_or(1), sort.unwrap_or_default());
    guarded(async { Ok(state.catalog()?.character(id, page, sort).await?) }).await
}

/// The characters of a show with their voices in every language.
#[tauri::command]
pub async fn catalog_cast(
    state: State<'_, AppState>,
    anilist_id: AnilistId,
) -> Result<Vec<VoicedCharacter>, CommandError> {
    guarded(async { Ok(state.catalog()?.cast(anilist_id).await?) }).await
}

/// AniList's entries for a title, for "Wrong show?".
#[tauri::command]
pub async fn catalog_search_metadata(
    state: State<'_, AppState>,
    title: String,
) -> Result<Vec<ShowInfo>, CommandError> {
    guarded(async { Ok(state.catalog()?.search_metadata(&title).await?) }).await
}

/// Retry of the offline banner: one small request to AniList, never to the source. What it
/// finds is told by the connection event.
#[tauri::command]
pub async fn catalog_check_connection(state: State<'_, AppState>) -> Result<(), CommandError> {
    guarded(async { Ok(state.catalog()?.check_connection().await?) }).await
}

/// "Wrong show?". Answers with the show to go on with.
#[tauri::command]
pub async fn catalog_rematch(
    state: State<'_, AppState>,
    show: WantedShow,
    to: Rematch,
) -> Result<WantedShow, CommandError> {
    guarded(rematch(&state, show, to)).await
}

/// Per-episode titles, synopses, and air dates cached from Kitsu.
#[tauri::command]
pub async fn catalog_episode_metadata(
    state: State<'_, AppState>,
    anilist_id: AnilistId,
) -> Result<Vec<moonreel_storage::EpisodeMetadata>, CommandError> {
    guarded(async { Ok(state.catalog()?.episode_metadata(anilist_id).await?) }).await
}
