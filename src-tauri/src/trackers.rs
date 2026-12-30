// SPDX-License-Identifier: GPL-3.0-or-later

//! Puts the tracker service of `crates/trackers` together from what the host knows, and tells
//! the page what it does. The rules are the crate's.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use moonreel_catalog::Catalog;
use moonreel_common::http::Connection;
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_common::limiter::Limiter;
use moonreel_common::time::unix_now;
use moonreel_storage::Database;
use moonreel_storage::settings::SettingsStore;
use moonreel_trackers::anilist::AnilistTracker;
use moonreel_trackers::mal::MalTracker;
use moonreel_trackers::pending::PendingLogins;
use moonreel_trackers::secrets::{KeychainTokenStore, TokenStore};
use moonreel_trackers::service::{ServiceEvent, ServiceParts, TrackerService};
use moonreel_trackers::{Line, MalIdLookup, TrackerError};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::catalog::Listings;
use crate::events::{TRACKER_CONFLICT_EVENT, TRACKER_SYNC_EVENT, library_changed};
use crate::notifications;
use crate::start::StartClock;
use crate::state::AppState;

/// MyAnimeList names no limit. This is slow enough for any that it may have.
const MAL_REQUEST_EVERY: Duration = Duration::from_secs(1);

pub struct Trackers {
    pub service: TrackerService,
    /// The sign-ins that wait for their answer.
    pub pending_logins: PendingLogins,
    connection: Connection,
}

/// What the service tells the page.
pub type Events = UnboundedReceiver<ServiceEvent>;

impl Trackers {
    /// Asks nobody.
    pub fn start(
        database: Database,
        settings: Arc<SettingsStore>,
        listings: &Listings,
        version: &str,
        tokens_without_keychain: PathBuf,
    ) -> (Self, Events) {
        let tokens: Arc<dyn TokenStore> =
            Arc::new(KeychainTokenStore::new("moonreel", tokens_without_keychain));
        let connection = Connection::new(listings.client(version, &settings.current().proxy));
        // AniList counts the requests for the lists and those for the account together.
        let anilist = Line::new(connection.clone(), listings.limiter.clone());
        let mal = Line::new(connection.clone(), Limiter::one_every(MAL_REQUEST_EVERY));
        let (service, events) = TrackerService::new(ServiceParts {
            database,
            settings,
            anilist: Arc::new(AnilistTracker::new(anilist, tokens.clone())),
            mal: Arc::new(MalTracker::new(mal, tokens.clone())),
            tokens,
            lookup: Arc::new(CatalogLookup(listings.catalog.clone())),
            now: Box::new(unix_now),
        });
        let trackers = Self {
            service,
            pending_logins: PendingLogins::default(),
            connection,
        };
        (trackers, events)
    }

    /// Takes the setting `network.proxy` from the next request on.
    pub fn set_proxy(&self, listings: &Listings, version: &str, proxy: &str) {
        self.connection.set(listings.client(version, proxy));
    }
}

/// AniList, asked through the catalog.
struct CatalogLookup(Arc<Catalog>);

#[async_trait]
impl MalIdLookup for CatalogLookup {
    async fn anilist_ids(
        &self,
        mal_ids: &[MalId],
    ) -> Result<HashMap<MalId, AnilistId>, TrackerError> {
        self.0
            .lookup_mal_ids(mal_ids)
            .await
            .map_err(|err| TrackerError::Network(err.to_string()))
    }
}

/// Syncs for as long as the app runs, once its page is there and the notice is accepted.
pub fn begin(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        app.state::<StartClock>().page_is_there().await;
        let state = app.state::<AppState>();
        state.notice_accepted().await;
        if let Ok(trackers) = state.trackers() {
            trackers.service.run().await;
        }
    });
}

/// The events of the trackers (docs/03-architecture.md, Events).
pub fn forward_events(app: &AppHandle, mut events: Events) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.recv().await {
            // An event that cannot be sent has no page to reach.
            let _ = match event {
                ServiceEvent::Sync(sync) => app.emit(TRACKER_SYNC_EVENT, sync),
                ServiceEvent::Conflict(conflict) => {
                    notifications::follow_trackers(&app).await;
                    app.emit(TRACKER_CONFLICT_EVENT, conflict)
                }
                ServiceEvent::LibraryChanged(id) => {
                    library_changed(&app, id);
                    Ok(())
                }
                ServiceEvent::MarksCleared(id) => {
                    app.state::<AppState>().marks_cleared(Some(id));
                    Ok(())
                }
                ServiceEvent::AccountsChanged => {
                    notifications::follow_trackers(&app).await;
                    Ok(())
                }
            };
        }
    });
}
