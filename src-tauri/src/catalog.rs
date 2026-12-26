// SPDX-License-Identifier: GPL-3.0-or-later
//! Puts the catalog of `crates/catalog` together from what the host knows. The rules are the
//! crate's.

use std::path::PathBuf;
use std::sync::Arc;

use moonreel_catalog::{Catalog, CatalogParts};
use moonreel_common::http::HttpClient;
use moonreel_storage::Database;
use moonreel_storage::settings::SettingsStore;

use crate::overrides::Overrides;

/// The catalog, and where this run may ask.
pub struct Listings {
    pub catalog: Catalog,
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
        let catalog = Catalog::new(CatalogParts {
            http: server.client(version, &settings.current().proxy),
            endpoint: server.endpoint(),
            database,
            settings,
            images,
        });
        Self { catalog, server }
    }

    /// Takes the setting `network.proxy` from the next request on.
    pub fn set_proxy(&self, version: &str, proxy: &str) {
        self.catalog.set_http(self.server.client(version, proxy));
    }
}

/// AniList and its picture host.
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

    fn client(&self, version: &str, proxy: &str) -> Option<HttpClient> {
        HttpClient::new(version, proxy)
            .inspect_err(|error| tracing::warn!(%error, "the catalog cannot connect"))
            .ok()
    }
}

/// An `e2e` build asks the mock server it was given, or nobody: it never reaches AniList.
#[cfg(feature = "e2e")]
struct Server(Option<std::net::SocketAddr>);

#[cfg(feature = "e2e")]
impl Server {
    fn of_this_run(overrides: &Overrides) -> Self {
        Self(overrides.anilist)
    }

    fn endpoint(&self) -> String {
        match self.0 {
            Some(address) => format!("http://{address}/graphql"),
            None => moonreel_catalog::anilist::ENDPOINT.into(),
        }
    }

    fn client(&self, _version: &str, _proxy: &str) -> Option<HttpClient> {
        HttpClient::for_tests(&self.0?.to_string()).ok()
    }
}
