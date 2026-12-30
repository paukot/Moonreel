// SPDX-License-Identifier: GPL-3.0-or-later

//! Local-first anime library commands and Miruro-style AniList discovery
//! (docs/04-local-library.md, docs/02-screens-and-flows.md).

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use moonreel_catalog::{Catalog, DiscoverQuery, ShowInfo};
use moonreel_common::error::CommandError;
use moonreel_common::ids::AnilistId;
use moonreel_library::{
    CandidateShow, LibraryError, LibraryService, MetadataLookup, RelatedShow, ScanProgress,
    ScanSummary,
};
use moonreel_storage::{LibraryRoot, LocalAvailability, LocalGroup, LocalMediaFile, ShowData};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State, WebviewWindow};
use tokio::sync::mpsc;
use ts_rs::TS;

use crate::desktop;
use crate::dialog;
use crate::events::{LIBRARY_SCAN_PROGRESS_EVENT, library_changed};
use crate::state::AppState;

/// One local show entry with its availability summary and cached AniList metadata (if any).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LocalShowSummary {
    pub anilist_id: AnilistId,
    pub availability: LocalAvailability,
    pub info: Option<ShowInfo>,
}

/// Paginated response for Miruro-style AniList Discover queries.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DiscoverResponse {
    pub shows: Vec<ShowInfo>,
    pub current_page: u32,
    pub has_next_page: bool,
    pub total: u32,
}

struct CatalogLookup {
    catalog: Arc<Catalog>,
}

fn to_candidate(s: ShowData) -> CandidateShow {
    CandidateShow {
        anilist_id: s.anilist_id,
        title_romaji: s.title_romaji,
        title_english: s.title_english,
        title_native: s.title_native,
        synonyms: s.synonyms,
        format: s.format,
        season_year: s.season_year,
        episodes: s.episodes_total,
    }
}

#[async_trait]
impl MetadataLookup for CatalogLookup {
    async fn search_titles(
        &self,
        titles: &[String],
    ) -> Result<Vec<Vec<CandidateShow>>, LibraryError> {
        let batches = self
            .catalog
            .lookup_titles(titles)
            .await
            .map_err(|err| LibraryError::Lookup(err.to_string()))?;
        Ok(batches
            .into_iter()
            .map(|batch| batch.into_iter().map(to_candidate).collect())
            .collect())
    }

    async fn relations(&self, id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
        let detail = self
            .catalog
            .lookup_detail(id)
            .await
            .map_err(|err| LibraryError::Lookup(err.to_string()))?;
        let Some(show) = detail else {
            return Ok(Vec::new());
        };
        Ok(show
            .relations
            .into_iter()
            .map(|r| RelatedShow {
                anilist_id: r.anilist_id,
                relation: r.relation,
                format: r.format,
                title: r.title_english.or(r.title_romaji).unwrap_or_default(),
            })
            .collect())
    }
}

#[tauri::command]
pub async fn local_roots_list(
    state: State<'_, AppState>,
) -> Result<Vec<LibraryRoot>, CommandError> {
    crate::error::guarded(async {
        let db = state.database()?.clone();
        LibraryService::new(db).roots().await.map_err(Into::into)
    })
    .await
}

#[tauri::command]
pub async fn local_root_add(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<LibraryRoot>, CommandError> {
    crate::error::guarded(async {
        let Some(folder) = dialog::open_folder(&window).await? else {
            return Ok(None);
        };
        let db = state.database()?.clone();
        let root = LibraryService::new(db).add_root(&folder).await?;
        state.notify_roots_changed();
        library_changed(&app, None);
        Ok(Some(root))
    })
    .await
}

#[tauri::command]
pub async fn local_root_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    root_id: i64,
) -> Result<(), CommandError> {
    crate::error::guarded(async {
        let db = state.database()?.clone();
        LibraryService::new(db).remove_root(root_id).await?;
        state.notify_roots_changed();
        library_changed(&app, None);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn local_root_set_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    root_id: i64,
    enabled: bool,
) -> Result<(), CommandError> {
    crate::error::guarded(async {
        let db = state.database()?.clone();
        LibraryService::new(db)
            .set_root_enabled(root_id, enabled)
            .await?;
        state.notify_roots_changed();
        library_changed(&app, None);
        Ok(())
    })
    .await
}

/// Shared scan runner used by both the `local_scan` IPC command and background automation
/// (startup auto-scan & filesystem watcher). Prevents overlapping scans.
pub(crate) async fn run_local_scan(
    app: &AppHandle,
    state: &AppState,
    with_lookup: bool,
) -> Result<ScanSummary, CommandError> {
    let Some(_scan_guard) = state.try_begin_scan() else {
        return Ok(ScanSummary::default());
    };
    let db = state.database()?.clone();
    let service = LibraryService::new(db);
    let lookup = with_lookup
        .then(|| {
            state
                .shared_catalog()
                .map(|catalog| CatalogLookup { catalog })
        })
        .flatten();

    let (tx, mut rx) = mpsc::unbounded_channel::<ScanProgress>();
    let emit_app = app.clone();
    let forwarder = tokio::spawn(async move {
        while let Some(progress) = rx.recv().await {
            let _ = emit_app.emit(LIBRARY_SCAN_PROGRESS_EVENT, progress);
        }
    });

    let result = service
        .scan_all(lookup.as_ref().map(|l| l as &dyn MetadataLookup), Some(&tx))
        .await;
    drop(tx);
    let _ = forwarder.await;

    let summary = result?;
    if summary.files_added_or_updated > 0
        || summary.files_marked_missing > 0
        || summary.groups_matched > 0
    {
        library_changed(app, None);
    }
    Ok(summary)
}

#[tauri::command]
pub async fn local_scan(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ScanSummary, CommandError> {
    crate::error::guarded(async { run_local_scan(&app, &state, true).await }).await
}

#[tauri::command]
pub async fn local_unmatched_list(
    state: State<'_, AppState>,
) -> Result<Vec<LocalGroup>, CommandError> {
    crate::error::guarded(async {
        let db = state.database()?.clone();
        LibraryService::new(db)
            .unmatched_groups()
            .await
            .map_err(Into::into)
    })
    .await
}

#[tauri::command]
pub async fn local_group_match(
    app: AppHandle,
    state: State<'_, AppState>,
    group_id: i64,
    anilist_id: Option<AnilistId>,
) -> Result<(), CommandError> {
    crate::error::guarded(async {
        let db = state.database()?.clone();
        LibraryService::new(db)
            .set_manual_match(group_id, anilist_id)
            .await?;
        library_changed(&app, anilist_id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn local_show_files(
    state: State<'_, AppState>,
    anilist_id: AnilistId,
) -> Result<Vec<LocalMediaFile>, CommandError> {
    crate::error::guarded(async {
        let db = state.database()?;
        db.local_files_for_show(anilist_id)
            .await
            .map_err(Into::into)
    })
    .await
}

#[tauri::command]
pub async fn local_show_groups(
    state: State<'_, AppState>,
    anilist_id: AnilistId,
) -> Result<Vec<LocalGroup>, CommandError> {
    crate::error::guarded(async {
        let db = state.database()?;
        db.local_groups_for_show(anilist_id)
            .await
            .map_err(Into::into)
    })
    .await
}

#[tauri::command]
pub async fn local_purge_missing(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<u64, CommandError> {
    crate::error::guarded(async {
        let db = state.database()?;
        let removed = db.purge_missing_local_files().await?;
        if removed > 0 {
            library_changed(&app, None);
        }
        Ok(removed)
    })
    .await
}

#[tauri::command]
pub async fn local_group_files(
    state: State<'_, AppState>,
    group_id: i64,
) -> Result<Vec<LocalMediaFile>, CommandError> {
    crate::error::guarded(async {
        let db = state.database()?;
        db.local_files_for_group(group_id).await.map_err(Into::into)
    })
    .await
}

#[tauri::command]
pub async fn local_availability(
    state: State<'_, AppState>,
) -> Result<Vec<LocalShowSummary>, CommandError> {
    crate::error::guarded(async {
        let db = state.database()?;
        let map = db.local_availability_map().await?;
        let ids: Vec<AnilistId> = map.keys().copied().collect();
        let mut known = db.known_shows(&ids).await?;
        let summaries = map.into_iter().map(|(anilist_id, availability)| {
            let stored = known.remove(&anilist_id).and_then(|show| show.stored);
            LocalShowSummary {
                anilist_id,
                availability,
                info: stored.map(|stored| stored.data.into()),
            }
        });
        let mut out: Vec<LocalShowSummary> = summaries.collect();
        out.sort_by_key(|entry| entry.anilist_id);
        Ok(out)
    })
    .await
}

#[tauri::command]
pub async fn local_reveal_file(
    state: State<'_, AppState>,
    file_id: i64,
) -> Result<(), CommandError> {
    crate::error::guarded(async {
        let db = state.database()?;
        let Some(file) = db.local_file_by_id(file_id).await? else {
            return Err(CommandError::new("library.file_missing"));
        };
        desktop::reveal(Path::new(&file.path))
            .await
            .map_err(|err| CommandError::internal(err.to_string()))
    })
    .await
}

#[tauri::command]
pub async fn catalog_discover(
    state: State<'_, AppState>,
    filter: DiscoverQuery,
) -> Result<DiscoverResponse, CommandError> {
    crate::error::guarded(async {
        let result = state.catalog()?.discover(&filter).await?;
        Ok(DiscoverResponse {
            shows: result.shows.into_iter().map(ShowInfo::from).collect(),
            current_page: result.current_page,
            has_next_page: result.has_next_page,
            total: result.total,
        })
    })
    .await
}
