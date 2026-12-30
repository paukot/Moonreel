// SPDX-License-Identifier: GPL-3.0-or-later

//! Thin Tauri IPC glue for tracker OAuth sign-in, two-way sync, and conflict resolution
//! (docs/08-metadata-and-trackers.md, Trackers). Sync business logic lives in `moonreel_trackers`.

use moonreel_catalog::HomeShow;
use moonreel_common::error::CommandError;
use moonreel_common::ids::AnilistId;
use moonreel_storage::{Favourite, FavouriteKind, SyncConflictRow, TrackerAccount, TrackerKind};
use moonreel_trackers::account::{
    ActivityLikes, ActivityPage, AnilistNotice, AnilistProfile, FollowingPage, ShowOnAnilist, Vote,
};
use moonreel_trackers::mal_account::{MalNumbers, MalProfile};
use moonreel_trackers::{
    ConflictChoice, ListComparison, LoginStart, SyncReport, anilist, loopback, mal,
};
use serde::Serialize;
use tauri::{AppHandle, State};
use ts_rs::TS;

use crate::error::guarded;
use crate::state::AppState;

/// What one connected tracker is doing, and what it has still to be told.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct TrackerQueue {
    pub tracker: TrackerKind,
    pub running: bool,
    /// Why the last sync did not reach its end.
    pub error: Option<CommandError>,
    /// The shows that are sent soon and have not failed.
    pub waiting: u32,
    pub failed: Vec<FailedShow>,
}

/// A show that a tracker did not take.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct FailedShow {
    pub show: HomeShow,
    /// The error code.
    pub error: String,
    /// None once it was given up, until the user asks for it.
    pub retry_at: Option<i64>,
}

/// The shows on a list here that a tracker with an account has no entry for.
pub async fn missing(
    state: &AppState,
    tracker: TrackerKind,
) -> Result<Vec<HomeShow>, CommandError> {
    let ids = state.database()?.not_on_tracker(tracker).await?;
    Ok(state.catalog()?.home_shows(&ids).await?)
}

#[tauri::command]
pub async fn trackers_missing(
    state: State<'_, AppState>,
    tracker: TrackerKind,
) -> Result<Vec<HomeShow>, CommandError> {
    guarded(missing(&state, tracker)).await
}

#[tauri::command]
pub async fn trackers_status(
    state: State<'_, AppState>,
) -> Result<Vec<TrackerAccount>, CommandError> {
    guarded(async { Ok(state.database()?.tracker_accounts_list().await?) }).await
}

pub async fn queue(state: &AppState) -> Result<Vec<TrackerQueue>, CommandError> {
    let mut queues = Vec::new();
    for tracker in state.trackers()?.service.state().await? {
        let (failed, waiting): (Vec<_>, Vec<_>) = tracker
            .outbox
            .into_iter()
            .partition(|row| row.error.is_some());
        let ids: Vec<_> = failed.iter().map(|row| row.anilist_id).collect();
        let shows = state.catalog()?.home_shows(&ids).await?;
        let failed = shows.into_iter().zip(failed).map(|(show, row)| FailedShow {
            show,
            error: row.error.unwrap_or_default(),
            retry_at: row.due_at,
        });
        queues.push(TrackerQueue {
            tracker: tracker.tracker,
            running: tracker.running,
            error: tracker.error,
            waiting: u32::try_from(waiting.len()).unwrap_or(u32::MAX),
            failed: failed.collect(),
        });
    }
    Ok(queues)
}

#[tauri::command]
pub async fn trackers_queue(state: State<'_, AppState>) -> Result<Vec<TrackerQueue>, CommandError> {
    guarded(queue(&state)).await
}

/// How a user can sign in to one tracker.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct TrackerClient {
    pub tracker: TrackerKind,
    /// Whether Moonreel itself is registered there. If not, the user needs a client of their own.
    pub built_in: bool,
    /// The addresses to register for a client of one's own.
    pub redirects: Vec<String>,
}

#[tauri::command]
pub async fn trackers_clients(
    state: State<'_, AppState>,
) -> Result<Vec<TrackerClient>, CommandError> {
    guarded(async {
        let identifiers = state.trackers()?.service.identifiers();
        let client = |tracker, redirects| TrackerClient {
            tracker,
            built_in: identifiers.of(tracker).is_some(),
            redirects,
        };
        Ok(vec![
            client(TrackerKind::Anilist, vec![anilist::REDIRECT_URI.into()]),
            client(
                TrackerKind::Mal,
                vec![loopback::address(), mal::LINK_REDIRECT_URI.into()],
            ),
        ])
    })
    .await
}

#[tauri::command]
pub async fn trackers_begin_login(
    app: AppHandle,
    tracker: TrackerKind,
) -> Result<LoginStart, CommandError> {
    guarded(crate::trackers::begin_login(&app, tracker)).await
}

/// `pasted` is a token, a code, or the address the browser ended at.
#[tauri::command]
pub async fn trackers_finish_login(
    state: State<'_, AppState>,
    tracker: TrackerKind,
    pasted: String,
) -> Result<TrackerAccount, CommandError> {
    guarded(async {
        let service = &state.trackers()?.service;
        Ok(service.finish_login(tracker, &pasted).await?)
    })
    .await
}

/// What the first sync will find.
#[tauri::command]
pub async fn trackers_compare(
    state: State<'_, AppState>,
    tracker: TrackerKind,
) -> Result<ListComparison, CommandError> {
    guarded(async { Ok(state.trackers()?.service.compare(tracker).await?) }).await
}

#[tauri::command]
pub async fn trackers_disconnect(
    state: State<'_, AppState>,
    tracker: TrackerKind,
) -> Result<(), CommandError> {
    guarded(async { Ok(state.trackers()?.service.disconnect(tracker).await?) }).await
}

#[tauri::command]
pub async fn trackers_sync_now(
    state: State<'_, AppState>,
    tracker: TrackerKind,
) -> Result<SyncReport, CommandError> {
    guarded(async { Ok(state.trackers()?.service.sync_now(tracker).await?) }).await
}

/// Tries the shows that failed again.
#[tauri::command]
pub async fn trackers_retry(
    state: State<'_, AppState>,
    tracker: TrackerKind,
) -> Result<(), CommandError> {
    guarded(async { Ok(state.trackers()?.service.retry(tracker).await?) }).await
}

#[tauri::command]
pub async fn trackers_conflicts_list(
    state: State<'_, AppState>,
) -> Result<Vec<SyncConflictRow>, CommandError> {
    guarded(async { Ok(state.database()?.sync_conflicts_list().await?) }).await
}

#[tauri::command]
pub async fn trackers_conflict_resolve(
    state: State<'_, AppState>,
    conflict_id: i64,
    choice: ConflictChoice,
) -> Result<(), CommandError> {
    guarded(async {
        let service = &state.trackers()?.service;
        Ok(service.resolve(conflict_id, choice).await?)
    })
    .await
}

/// The AniList account with its numbers, as of the last hour.
#[tauri::command]
pub async fn trackers_profile(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AnilistProfile, CommandError> {
    guarded(async {
        crate::trackers::refresh_accounts(&app);
        Ok(state.trackers()?.anilist.profile().await?)
    })
    .await
}

/// The copy of the favourites that is kept here. Asks nobody.
#[tauri::command]
pub async fn trackers_favourites(
    state: State<'_, AppState>,
) -> Result<Vec<Favourite>, CommandError> {
    guarded(async { Ok(state.database()?.favourites().await?) }).await
}

#[tauri::command]
pub async fn trackers_set_favourite(
    state: State<'_, AppState>,
    kind: FavouriteKind,
    id: u32,
    on: bool,
) -> Result<(), CommandError> {
    guarded(async {
        state
            .trackers()?
            .anilist
            .set_favourite(kind, id, on)
            .await?;
        state.catalog()?.shows_added();
        Ok(())
    })
    .await
}

/// What the user and those they follow did with their lists at AniList.
#[tauri::command]
pub async fn trackers_activity(
    state: State<'_, AppState>,
    page: u32,
) -> Result<ActivityPage, CommandError> {
    guarded(async { Ok(state.trackers()?.anilist.activity(page).await?) }).await
}

/// Likes one of them, or takes that back.
#[tauri::command]
pub async fn trackers_like(
    state: State<'_, AppState>,
    id: u32,
    on: bool,
) -> Result<ActivityLikes, CommandError> {
    guarded(async { Ok(state.trackers()?.anilist.like(id, on).await?) }).await
}

/// Whom the user follows at AniList.
#[tauri::command]
pub async fn trackers_following(
    state: State<'_, AppState>,
    page: u32,
) -> Result<FollowingPage, CommandError> {
    guarded(async { Ok(state.trackers()?.anilist.following(page).await?) }).await
}

/// The MyAnimeList account with its numbers, as of the last hour.
#[tauri::command]
pub async fn trackers_mal_profile(state: State<'_, AppState>) -> Result<MalProfile, CommandError> {
    guarded(async { Ok(state.trackers()?.mal.profile().await?) }).await
}

/// What MyAnimeList's users think of a show, as of the last week. Nothing for one that is not
/// there.
#[tauri::command]
pub async fn trackers_mal_show(
    state: State<'_, AppState>,
    anilist_id: AnilistId,
) -> Result<Option<MalNumbers>, CommandError> {
    guarded(async { Ok(state.trackers()?.mal.show(anilist_id).await?) }).await
}

/// What the account has to do with one show.
#[tauri::command]
pub async fn trackers_show(
    state: State<'_, AppState>,
    anilist_id: AnilistId,
) -> Result<ShowOnAnilist, CommandError> {
    guarded(async { Ok(state.trackers()?.anilist.show(anilist_id).await?) }).await
}

#[tauri::command]
pub async fn trackers_recommend(
    state: State<'_, AppState>,
    anilist_id: AnilistId,
    recommended: AnilistId,
    vote: Vote,
) -> Result<(), CommandError> {
    guarded(async {
        let account = &state.trackers()?.anilist;
        Ok(account.recommend(anilist_id, recommended, vote).await?)
    })
    .await
}

/// AniList's own notifications, which count as read there from then on.
#[tauri::command]
pub async fn trackers_notifications(
    state: State<'_, AppState>,
) -> Result<Vec<AnilistNotice>, CommandError> {
    guarded(async { Ok(state.trackers()?.anilist.notifications().await?) }).await
}
