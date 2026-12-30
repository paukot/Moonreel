// SPDX-License-Identifier: GPL-3.0-or-later

//! Metadata: AniList, the cache of its shows and of their pictures
//! (docs/08-metadata-and-trackers.md).

pub mod anilist;
pub mod aniskip;
mod answers;
mod cards;
mod error;
mod home;
mod identity;
mod images;
pub mod kitsu;
mod lists;
mod results;
mod rows;
mod search;
mod shows;
mod shrink;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use moonreel_common::http::{Connection, HttpClient};
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_common::time::unix_now;
use moonreel_storage::settings::SettingsStore;
use moonreel_storage::{Database, EpisodeMetadata};
use tokio::sync::{Mutex, Notify, watch};

use crate::anilist::{AnilistClient, Limiter};
use crate::aniskip::AniSkip;
use crate::images::ImageCache;
use crate::results::Missing;

pub use anilist::{
    CharacterInfo, CharacterRole, DiscoverQuery, Filters, Person, PersonRef, StaffInfo, StaffWork,
    StudioInfo, StudioRef, TagFilter, Voice, VoiceRole, VoicedCharacter, WorksSort,
};
pub use answers::{CatalogSchedule, CharacterPage, DiscoverPage, StaffPage, StudioPage};
pub use cards::{NextEpisode, ShowCard};
pub use error::CatalogError;
pub use home::HomeShow;
pub use identity::{Moves, Rematch};
pub use images::{FrameRoute, Image, ImageRoute};
pub use lists::{
    HistoryItem, HistoryPage, LibraryItem, LibraryList, LibraryState, LocalShow, NotificationItem,
    StatsOverview, WatchedShow,
};
pub use rows::{CatalogRow, CatalogTaste, RowId};
pub use search::{OwnResults, SearchResults};
pub use shows::{CachedShow, ShowInfo, display_title};

/// What the catalog is made of.
pub struct CatalogParts {
    pub database: Database,
    pub settings: Arc<SettingsStore>,
    /// None: nothing may be asked.
    pub http: Option<HttpClient>,
    /// Shared with whoever else asks AniList.
    pub limiter: Limiter,
    /// Where AniList answers, [`anilist::ENDPOINT`] but for a test.
    pub endpoint: String,
    /// Where AniSkip answers, [`aniskip::ENDPOINT`] but for a test.
    pub aniskip: String,
    /// Where Kitsu answers, [`kitsu::ENDPOINT`] but for a test.
    pub kitsu: String,
    /// The folder of the image cache.
    pub images: PathBuf,
}

#[derive(Debug)]
pub struct Catalog {
    database: Database,
    settings: Arc<SettingsStore>,
    anilist: AnilistClient,
    aniskip: AniSkip,
    kitsu: String,
    /// Shared with the removal of a picture that is still being downloaded.
    images: Arc<ImageCache>,
    connection: Connection,
    missing: Missing,
    /// Told of every search of everything, so that the one before is given up.
    searches: watch::Sender<()>,
    /// Told that the library names more shows.
    added: Notify,
    /// Held while a show gets another ID or address.
    moving: Mutex<()>,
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
            anilist: AnilistClient::new(connection.clone(), parts.endpoint, parts.limiter),
            aniskip: AniSkip::new(connection.clone(), parts.aniskip),
            kitsu: parts.kitsu,
            images: Arc::new(ImageCache::new(
                parts.database.clone(),
                parts.settings.clone(),
                connection.clone(),
                parts.images,
            )),
            database: parts.database,
            settings: parts.settings,
            connection,
            missing: Missing::default(),
            searches: watch::Sender::new(()),
            added: Notify::new(),
            moving: Mutex::default(),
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

    /// A frame of a local video, from the cache or taken with `make`. `version` tells one content
    /// of the file from another.
    pub async fn frame(
        &self,
        route: FrameRoute,
        version: &str,
        make: impl Future<Output = Option<Vec<u8>>>,
    ) -> Result<Image, CatalogError> {
        self.images.frame(route, version, make).await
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

    /// Batch title lookup for local library matching (up to 10 titles per GraphQL request).
    pub async fn lookup_titles(
        &self,
        titles: &[String],
    ) -> Result<Vec<Vec<moonreel_storage::ShowData>>, CatalogError> {
        let batches = self
            .anilist
            .by_titles(titles, anilist::Priority::Background)
            .await?;
        let now = unix_now();
        for batch in &batches {
            let _ = self.database.put_listed_shows(batch, now).await;
        }
        Ok(batches)
    }

    /// The AniList IDs of shows known by their MyAnimeList IDs, for a tracker's list. The
    /// shows are kept, so that the next list finds them in the database. An ID AniList has
    /// no show for is missing from the answer.
    pub async fn lookup_mal_ids(
        &self,
        mal_ids: &[MalId],
    ) -> Result<HashMap<MalId, AnilistId>, CatalogError> {
        let shows = self
            .anilist
            .by_mal_ids(mal_ids, anilist::Priority::Background)
            .await?;
        let _ = self.database.put_listed_shows(&shows, unix_now()).await;
        let mut found = HashMap::new();
        for show in &shows {
            if let Some(mal_id) = show.mal_id {
                // AniList may give one MyAnimeList ID to several shows: the lowest ID
                // stands, as in the database.
                let id = found.entry(mal_id).or_insert(show.anilist_id);
                *id = (*id).min(show.anilist_id);
            }
        }
        Ok(found)
    }

    /// Fetches full details (including `relations`) for a show by AniList ID.
    pub async fn lookup_detail(
        &self,
        id: AnilistId,
    ) -> Result<Option<moonreel_storage::ShowData>, CatalogError> {
        if let Ok(Some(cached)) = self.database.show(id).await
            && cached.detail
        {
            return Ok(Some(cached.data));
        }
        let fetched = self
            .anilist
            .detail(id, anilist::Priority::Background)
            .await?;
        if let Some(ref show) = fetched {
            let _ = self
                .database
                .put_show(show, moonreel_common::time::unix_now())
                .await;
        }
        Ok(fetched)
    }

    /// Cached per-episode titles, synopses, and air dates from Kitsu (7-day TTL).
    /// Non-fatal on network error: returns cached rows or an empty list.
    pub async fn episode_metadata(
        &self,
        id: AnilistId,
    ) -> Result<Vec<EpisodeMetadata>, CatalogError> {
        const TTL_SECS: i64 = 7 * 24 * 3600;
        let (cached, fetched_at) = self.database.episode_metadata(id).await?;
        let now = unix_now();
        if let Some(ts) = fetched_at
            && now - ts < TTL_SECS
            && now >= ts
        {
            return Ok(cached);
        }
        if let Some(fresh) = kitsu::fetch_episodes(&self.connection, &self.kitsu, id).await {
            let _ = self.database.put_episode_metadata(id, &fresh, now).await;
            return Ok(fresh);
        }
        Ok(cached)
    }

    /// Fetches and caches an AniList CDN asset (character/staff portrait or recommendation cover).
    pub async fn anilist_asset(&self, url: &str) -> Result<Image, CatalogError> {
        self.images.anilist_asset(url).await
    }
}
