// SPDX-License-Identifier: GPL-3.0-or-later

//! Metadata that is not ani-cli's: AniList, the cache of its shows and of their pictures
//! (docs/08-metadata-and-trackers.md).

pub mod anilist;
pub mod aniskip;
mod connection;
mod error;
mod home;
mod identity;
mod images;
mod lists;
mod matcher;
mod normalize;
mod results;
mod shows;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use moonreel_common::http::HttpClient;
use moonreel_common::ids::{AnilistId, LocalId};
use moonreel_storage::Database;
use moonreel_storage::settings::SettingsStore;
use tokio::sync::{Mutex, Notify, watch};

use crate::anilist::{AnilistClient, Limiter};
use crate::aniskip::AniSkip;
use crate::images::ImageCache;
use crate::results::{Missing, Offers};

pub use connection::Connection;
pub use error::CatalogError;
pub use home::{CatalogHome, ContinueCard, HomeList, HomeLocal, HomeShow};
pub use identity::{Moves, Rematch, Source};
pub use images::{Image, ImageRoute};
pub use lists::{HistoryItem, HistoryPage, LibraryItem, LibraryList, LibraryState};
pub use matcher::{Candidate, Match, find_match};
pub use results::{MatchOutcome, MatchedResult, MatchedResults, ResultGuess};
pub use shows::{CachedShow, ShowInfo, display_title};

/// What the catalog is made of.
pub struct CatalogParts {
    pub database: Database,
    pub settings: Arc<SettingsStore>,
    /// None: nothing may be asked.
    pub http: Option<HttpClient>,
    /// Where AniList answers, [`anilist::ENDPOINT`] but for a test.
    pub endpoint: String,
    /// Where AniSkip answers, [`aniskip::ENDPOINT`] but for a test.
    pub aniskip: String,
    /// The folder of the image cache.
    pub images: PathBuf,
}

#[derive(Debug)]
pub struct Catalog {
    database: Database,
    settings: Arc<SettingsStore>,
    anilist: AnilistClient,
    aniskip: AniSkip,
    /// Shared with the removal of a picture that is still being downloaded.
    images: Arc<ImageCache>,
    connection: Connection,
    /// The number of the last call that matches results.
    matching: watch::Sender<u64>,
    offers: Offers,
    missing: Missing,
    /// Told that the library names more shows.
    added: Notify,
    /// Held while a show gets another ID or address.
    moving: Mutex<()>,
    /// The shows without an ID that were named in this run.
    identified: Mutex<HashMap<LocalId, AnilistId>>,
}

impl Catalog {
    /// Every report of whether a request got to AniList.
    pub fn reach(&self) -> watch::Receiver<bool> {
        self.anilist.reach()
    }

    /// Asks AniList one small thing, because the user wants to know whether it can be reached.
    pub async fn check_connection(&self) -> Result<(), CatalogError> {
        self.anilist.check().await
    }

    /// Asks nobody.
    pub fn new(parts: CatalogParts) -> Self {
        let connection = Connection::new(parts.http);
        Self {
            anilist: AnilistClient::new(connection.clone(), parts.endpoint, Limiter::default()),
            aniskip: AniSkip::new(connection.clone(), parts.aniskip),
            images: Arc::new(ImageCache::new(
                parts.database.clone(),
                parts.settings.clone(),
                connection.clone(),
                parts.images,
            )),
            database: parts.database,
            settings: parts.settings,
            connection,
            matching: watch::Sender::new(0),
            offers: Offers::default(),
            missing: Missing::default(),
            added: Notify::new(),
            moving: Mutex::default(),
            identified: Mutex::default(),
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

    /// The poster of a show as a file, for what cannot be handed its bytes. None when there is
    /// none to be had.
    pub async fn poster_file(&self, id: AnilistId) -> Option<PathBuf> {
        match self.images.poster(id).await {
            Ok(file) => Some(file),
            Err(error) => {
                tracing::debug!(%error, "there is no file for a poster");
                None
            }
        }
    }
}
