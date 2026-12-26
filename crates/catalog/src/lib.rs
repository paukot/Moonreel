// SPDX-License-Identifier: GPL-3.0-or-later

//! Metadata that is not ani-cli's: AniList, the cache of its shows and of their pictures
//! (docs/08-metadata-and-trackers.md).

pub mod anilist;
mod connection;
mod error;
mod home;
mod images;
mod matcher;
mod normalize;
mod shows;

use std::path::PathBuf;
use std::sync::Arc;

use moonreel_common::http::HttpClient;
use moonreel_storage::Database;
use moonreel_storage::settings::SettingsStore;

use crate::anilist::{AnilistClient, Limiter};
use crate::images::ImageCache;

pub use connection::Connection;
pub use error::CatalogError;
pub use home::{CatalogHome, HomeList};
pub use images::{Image, ImageRoute};
pub use matcher::{Candidate, Match, find_match};
pub use shows::{CachedShow, ShowInfo, display_title};

/// What the catalog is made of.
pub struct CatalogParts {
    pub database: Database,
    pub settings: Arc<SettingsStore>,
    /// None: nothing may be asked.
    pub http: Option<HttpClient>,
    /// Where AniList answers, [`anilist::ENDPOINT`] but for a test.
    pub endpoint: String,
    /// The folder of the image cache.
    pub images: PathBuf,
}

#[derive(Debug)]
pub struct Catalog {
    database: Database,
    settings: Arc<SettingsStore>,
    anilist: AnilistClient,
    images: ImageCache,
    connection: Connection,
}

impl Catalog {
    /// Asks nobody.
    pub fn new(parts: CatalogParts) -> Self {
        let connection = Connection::new(parts.http);
        Self {
            anilist: AnilistClient::new(connection.clone(), parts.endpoint, Limiter::default()),
            images: ImageCache::new(
                parts.database.clone(),
                parts.settings.clone(),
                connection.clone(),
                parts.images,
            ),
            database: parts.database,
            settings: parts.settings,
            connection,
        }
    }

    /// Takes another client from the next request on: the proxy setting has changed.
    pub fn set_http(&self, client: Option<HttpClient>) {
        self.connection.set(client);
    }

    /// A poster or banner, from the cache or fetched into it.
    pub async fn image(&self, route: ImageRoute) -> Result<Image, CatalogError> {
        self.images.get(route).await
    }
}
