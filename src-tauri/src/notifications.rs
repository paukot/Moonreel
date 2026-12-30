// SPDX-License-Identifier: GPL-3.0-or-later

//! Stores what happened while the user was elsewhere, for the bell of the page. What the
//! desktop shows is apart from it, and opt-in (docs/08-metadata-and-trackers.md,
//! Notifications).

use moonreel_common::error::CommandError;
use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::{Database, Notice, StorageError};
use moonreel_updates::AppUpdate;
use tauri::{AppHandle, Emitter, Manager};

use crate::events::{NOTIFICATIONS_CHANGED_EVENT, NotificationsChanged};
use crate::state::AppState;

/// Runs a change of the stored notifications, and tells the page when there was one. The work
/// that led to it does not fail over them.
async fn change(
    app: &AppHandle,
    how: impl AsyncFnOnce(&Database, i64) -> Result<bool, StorageError>,
) {
    let state = app.state::<AppState>();
    let Ok(database) = state.database() else {
        return;
    };
    let changed = match how(database, unix_now()).await {
        Ok(false) => return,
        Ok(true) => tell_the_page(app, database).await,
        Err(error) => Err(error),
    };
    if let Err(error) = changed {
        tracing::warn!(%error, "the notifications could not be changed");
    }
}

async fn tell_the_page(app: &AppHandle, database: &Database) -> Result<(), StorageError> {
    let unread = database.unread_notifications().await?;
    // An event that cannot be sent has no page to reach.
    let _ = app.emit(NOTIFICATIONS_CHANGED_EVENT, NotificationsChanged { unread });
    Ok(())
}

pub async fn aired(app: &AppHandle, show: AnilistId, episode: u32) {
    change(app, async |database, now| {
        database
            .notify(&Notice::Aired { episode }, Some(show), now)
            .await
    })
    .await;
}

/// After a scan that began at `since`.
pub async fn files_came(app: &AppHandle, since: i64) {
    change(app, async |database, now| {
        database.notify_new_files(since, now).await
    })
    .await;
}

/// After anything that may have changed the conflicts or the state of an account.
pub async fn follow_trackers(app: &AppHandle) {
    change(app, async |database, now| {
        database.notify_of_trackers(now).await
    })
    .await;
}

pub async fn follow_updates(app: &AppHandle, update: &AppUpdate) {
    // Nothing is known before the first answer of this run.
    if !update.answered {
        return;
    }
    let offer = update.offer.as_ref().filter(|offer| !offer.skipped);
    let version = offer.map(|offer| offer.version.clone());
    change(app, async |database, now| {
        let gone = database.forget_updates_but(version.as_deref()).await?;
        let Some(version) = version else {
            return Ok(gone);
        };
        let new = database
            .notify(&Notice::AppUpdate { version }, None, now)
            .await?;
        Ok(gone || new)
    })
    .await;
}

/// Marks one as read, or all of them.
pub async fn read(app: &AppHandle, state: &AppState, id: Option<i64>) -> Result<(), CommandError> {
    let database = state.database()?;
    if database.read_notifications(id, unix_now()).await? {
        tell_the_page(app, database).await?;
    }
    Ok(())
}
