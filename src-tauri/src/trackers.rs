// SPDX-License-Identifier: GPL-3.0-or-later

//! Puts the tracker service of `crates/trackers` together from what the host knows, and tells
//! the page what it does. The rules are the crate's.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use moonreel_catalog::Catalog;
use moonreel_common::error::CommandError;
use moonreel_common::http::Connection;
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_common::install_kind::own_image;
use moonreel_common::limiter::Limiter;
use moonreel_common::time::unix_now;
use moonreel_storage::Database;
use moonreel_storage::TrackerKind;
use moonreel_storage::settings::SettingsStore;
use moonreel_trackers::account::AnilistAccount;
use moonreel_trackers::anilist::AnilistTracker;
use moonreel_trackers::identifiers::Identifiers;
use moonreel_trackers::loopback::{self, Loopback, Words};
use moonreel_trackers::mal::MalTracker;
use moonreel_trackers::mal_account::MalAccount;
use moonreel_trackers::secrets::{KeychainTokenStore, TokenStore};
use moonreel_trackers::service::{
    ServiceEvent, ServiceParts, SyncStep, TrackerService, TrackerSync,
};
use moonreel_trackers::sign_in::{LIFETIME_S, tracker_of_link};
use moonreel_trackers::{Line, LoginStart, MalIdLookup, TrackerError};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::catalog::Listings;
use crate::desktop::scheme;
use crate::events::{
    AUTH_CALLBACK_EVENT, AuthCallback, TRACKER_CONFLICT_EVENT, TRACKER_SYNC_EVENT, library_changed,
};
use crate::start::StartClock;
use crate::state::AppState;
use crate::{lifecycle, notifications};

/// MyAnimeList names no limit. This is slow enough for any that it may have.
const MAL_REQUEST_EVERY: Duration = Duration::from_secs(1);

pub struct Trackers {
    pub service: TrackerService,
    /// What the AniList account holds beside its list.
    pub anilist: AnilistAccount,
    /// What the MyAnimeList account adds beside its list.
    pub mal: MalAccount,
    /// Waits for the browser at an address of this computer.
    listening: tokio::sync::Mutex<Option<JoinHandle<()>>>,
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
        let anilist = Arc::new(AnilistTracker::new(anilist, tokens.clone()));
        let account = AnilistAccount::new(anilist.clone(), database.clone(), Box::new(unix_now));
        let mal = Arc::new(MalTracker::new(mal, tokens.clone()));
        let lookup = Arc::new(CatalogLookup(listings.catalog.clone()));
        let mal_account = MalAccount::new(
            mal.clone(),
            lookup.clone(),
            database.clone(),
            Box::new(unix_now),
        );
        let (service, events) = TrackerService::new(ServiceParts {
            database,
            settings,
            anilist,
            mal,
            tokens,
            lookup,
            identifiers: Identifiers::built_in(),
            now: Box::new(unix_now),
        });
        let trackers = Self {
            service,
            anilist: account,
            mal: mal_account,
            listening: tokio::sync::Mutex::default(),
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

/// Starts a sign-in, and gets ready for the browser that comes back from it.
pub async fn begin_login(
    app: &AppHandle,
    tracker: TrackerKind,
) -> Result<LoginStart, CommandError> {
    let state = app.state::<AppState>();
    let trackers = state.trackers()?;
    match tracker {
        TrackerKind::Anilist => {
            take_links(app).await;
            Ok(trackers.service.begin_login(tracker, None)?)
        }
        TrackerKind::Mal => {
            let mut listening = trackers.listening.lock().await;
            if let Some(before) = listening.take() {
                before.abort();
                // The port is free only once it is gone.
                let _ = before.await;
            }
            let loopback = Loopback::open(loopback::PORT).await;
            let loopback = loopback
                .inspect_err(|error| tracing::warn!(%error, "the browser cannot answer here"))
                .ok();
            let address = loopback.as_ref().map(Loopback::address);
            let login = trackers.service.begin_login(tracker, address)?;
            if let Some(loopback) = loopback {
                *listening = Some(listen(app, tracker, loopback, login.details.state.clone()));
            }
            Ok(login)
        }
    }
}

fn listen(
    app: &AppHandle,
    tracker: TrackerKind,
    loopback: Loopback,
    state: String,
) -> JoinHandle<()> {
    let words = {
        let words = |key: &str| {
            let state = app.state::<AppState>();
            let store = state.settings_store().ok();
            let word = store.and_then(|store| store.internal().host_strings.get(key).cloned());
            word.unwrap_or_default()
        };
        Words {
            title: words("host.sign_in.title"),
            body: words("host.sign_in.body"),
        }
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let longest = Duration::from_secs(LIFETIME_S.unsigned_abs());
        match tokio::time::timeout(longest, loopback.answer(&state, &words)).await {
            Ok(Ok(address)) => {
                // On its own: another sign-in ends this task.
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    lifecycle::show_window(&app);
                    finish_by_link(&app, tracker, &address).await;
                });
            }
            Ok(Err(error)) => tracing::warn!(%error, "the browser could not answer"),
            Err(_) => {}
        }
    })
}

/// An AppImage has nobody else to tell the desktop that the links are its own. Without it the
/// user copies the token.
async fn take_links(app: &AppHandle) {
    let (Some(image), Ok(data_home)) = (own_image(), app.path().data_dir()) else {
        return;
    };
    if let Err(error) = scheme::register(&image, &data_home).await {
        tracing::warn!(%error, "links are not handed to this AppImage");
    }
}

/// Finishes a sign-in with a link `moonreel://auth/…` that was opened, by whomever. Waits for
/// the page, which is not there yet when the link started the app.
pub fn open_link(app: &AppHandle, link: String) {
    let Some(tracker) = tracker_of_link(&link) else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        app.state::<StartClock>().page_is_there().await;
        finish_by_link(&app, tracker, &link).await;
    });
}

async fn finish_by_link(app: &AppHandle, tracker: TrackerKind, link: &str) {
    let state = app.state::<AppState>();
    let Ok(trackers) = state.trackers() else {
        return;
    };
    let error = trackers.service.finish_login_by_link(tracker, link).await;
    let error = error.err().map(CommandError::from);
    // An event that cannot be sent has no page to reach.
    let _ = app.emit(AUTH_CALLBACK_EVENT, AuthCallback { tracker, error });
}

/// Copies what Home shows of the accounts in the background, where that was not done for a while.
pub fn refresh_accounts(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let Ok(trackers) = state.trackers() else {
            return;
        };
        let read = tokio::join!(
            trackers.anilist.refresh_favourites(),
            trackers.mal.refresh_suggestions(),
        );
        let read = [
            (TrackerKind::Anilist, SyncStep::Favourites, read.0),
            (TrackerKind::Mal, SyncStep::Suggestions, read.1),
        ];
        for (tracker, step, read) in read {
            match read {
                Ok(false) => {}
                Ok(true) => {
                    if let Ok(catalog) = state.catalog() {
                        catalog.shows_added();
                    }
                    // An event that cannot be sent has no page to reach.
                    let _ = app.emit(TRACKER_SYNC_EVENT, TrackerSync { tracker, step });
                }
                Err(error) => tracing::info!(%error, ?tracker, "the account was not read"),
            }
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
                ServiceEvent::Sync(sync) => {
                    if matches!(sync.step, SyncStep::Finished { .. }) {
                        refresh_accounts(&app);
                    }
                    app.emit(TRACKER_SYNC_EVENT, sync)
                }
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
                    refresh_accounts(&app);
                    notifications::follow_trackers(&app).await;
                    Ok(())
                }
            };
        }
    });
}
