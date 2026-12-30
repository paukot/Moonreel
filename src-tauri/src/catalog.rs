// SPDX-License-Identifier: GPL-3.0-or-later
//! Puts the catalog of `crates/catalog` together from what the host knows. The rules are the
//! crate's.

use std::path::PathBuf;
use std::sync::Arc;

use moonreel_catalog::{Catalog, CatalogParts};
use moonreel_common::http::HttpClient;
use moonreel_common::limiter::Limiter;
use moonreel_storage::Database;
use moonreel_storage::settings::SettingsStore;
use moonreel_trackers::Line;
use moonreel_trackers::anilist::AnilistTracker;
use moonreel_trackers::identifiers::Identifiers;
use moonreel_trackers::mal::MalTracker;
#[cfg(feature = "e2e")]
use moonreel_trackers::secrets::FileTokenStore;
#[cfg(not(feature = "e2e"))]
use moonreel_trackers::secrets::KeychainTokenStore;
use moonreel_trackers::secrets::TokenStore;
use tauri::{AppHandle, Manager};

use crate::overrides::Overrides;
use crate::state::AppState;

/// Has AniList asked about the shows that an import left with a title at most.
pub fn describe_new_shows(app: &AppHandle) {
    if let Ok(catalog) = app.state::<AppState>().catalog() {
        catalog.shows_added();
    }
}

/// The catalog, and where this run may ask.
pub struct Listings {
    pub catalog: Arc<Catalog>,
    /// For whoever else asks AniList: it counts all requests together.
    pub limiter: Limiter,
    server: Server,
}

impl Listings {
    /// Asks nobody.
    pub fn start(
        database: Database,
        settings: Arc<SettingsStore>,
        images: PathBuf,
        version: &str,
        overrides: &Overrides,
    ) -> Self {
        let server = Server::of_this_run(overrides);
        let limiter = Limiter::default();
        let catalog = Catalog::new(CatalogParts {
            limiter: limiter.clone(),
            http: server.client(version, &settings.current().proxy),
            endpoint: server.endpoint(),
            aniskip: server.aniskip(),
            kitsu: moonreel_catalog::kitsu::ENDPOINT.into(),
            database,
            settings,
            images,
        });
        Self {
            catalog: Arc::new(catalog),
            limiter,
            server,
        }
    }

    /// Takes the setting `network.proxy` from the next request on.
    pub fn set_proxy(&self, version: &str, proxy: &str) {
        self.catalog.set_http(self.client(version, proxy));
    }

    /// A client for the hosts of this run. None when it cannot be made.
    pub fn client(&self, version: &str, proxy: &str) -> Option<HttpClient> {
        self.server.client(version, proxy)
    }

    /// The trackers of this run, which ask where the catalog does.
    pub fn anilist_tracker(&self, line: Line, tokens: Arc<dyn TokenStore>) -> AnilistTracker {
        AnilistTracker::new(line, tokens).with_endpoint(self.server.endpoint())
    }

    pub fn mal_tracker(&self, line: Line, tokens: Arc<dyn TokenStore>) -> MalTracker {
        self.server.mal(MalTracker::new(line, tokens))
    }

    pub fn identifiers(&self) -> Identifiers {
        self.server.identifiers()
    }

    /// `file` is for a system without a keychain.
    pub fn token_store(&self, file: PathBuf) -> Arc<dyn TokenStore> {
        self.server.token_store(file)
    }
}

/// AniList with its picture host, AniSkip, and the trackers.
#[cfg(not(feature = "e2e"))]
struct Server;

#[cfg(not(feature = "e2e"))]
impl Server {
    fn of_this_run(_overrides: &Overrides) -> Self {
        Self
    }

    fn endpoint(&self) -> String {
        moonreel_catalog::anilist::ENDPOINT.into()
    }

    fn aniskip(&self) -> String {
        moonreel_catalog::aniskip::ENDPOINT.into()
    }

    fn client(&self, version: &str, proxy: &str) -> Option<HttpClient> {
        HttpClient::new(version, proxy)
            .inspect_err(|error| tracing::warn!(%error, "the catalog cannot connect"))
            .ok()
    }

    fn mal(&self, tracker: MalTracker) -> MalTracker {
        tracker
    }

    fn identifiers(&self) -> Identifiers {
        Identifiers::built_in()
    }

    fn token_store(&self, file: PathBuf) -> Arc<dyn TokenStore> {
        Arc::new(KeychainTokenStore::new("moonreel", file))
    }
}

/// An `e2e` build asks the mock server it was given, and only beside a data folder of its own,
/// so that no made-up answer reaches a user's database. Without both it has no client and asks
/// nobody. Pictures come from the addresses in that database, and the mock's client would take
/// the real hosts too, should a row name one.
#[cfg(feature = "e2e")]
struct Server(Option<std::net::SocketAddr>);

#[cfg(feature = "e2e")]
impl Server {
    fn of_this_run(overrides: &Overrides) -> Self {
        Self(overrides.data.as_ref().and(overrides.anilist))
    }

    fn endpoint(&self) -> String {
        match self.0 {
            Some(address) => format!("http://{address}/graphql"),
            None => moonreel_catalog::anilist::ENDPOINT.into(),
        }
    }

    fn aniskip(&self) -> String {
        match self.0 {
            Some(address) => format!("http://{address}"),
            None => moonreel_catalog::aniskip::ENDPOINT.into(),
        }
    }

    fn client(&self, _version: &str, _proxy: &str) -> Option<HttpClient> {
        HttpClient::for_tests(&self.0?.to_string()).ok()
    }

    fn mal(&self, tracker: MalTracker) -> MalTracker {
        match self.0 {
            Some(address) => tracker.with_endpoints(
                format!("http://{address}/mal/token"),
                format!("http://{address}/mal/v2"),
            ),
            None => tracker,
        }
    }

    fn identifiers(&self) -> Identifiers {
        match self.0 {
            Some(_) => Identifiers {
                anilist: Some("made-up"),
                anilist_paste: Some("made-up"),
                mal: Some("made-up"),
            },
            None => Identifiers::built_in(),
        }
    }

    /// Never the keychain, which is the user's own.
    fn token_store(&self, file: PathBuf) -> Arc<dyn TokenStore> {
        Arc::new(FileTokenStore::new(file))
    }
}

#[cfg(all(test, feature = "e2e"))]
#[path = "catalog_test.rs"]
mod catalog_test;
