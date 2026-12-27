// SPDX-License-Identifier: GPL-3.0-or-later
//! Joins the modules that know a show by its AniList ID, which do not know each other: the
//! engine asks the catalog about shows, and the catalog says when one gets another ID. The
//! rules are theirs.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock, Weak};

use moonreel_catalog::{Catalog, Moves, Source};
use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber, LocalId, Mode, SourceShow, WantedShow};
use moonreel_common::toast::{Toast, ToastLevel};
use moonreel_downloads::{Downloads, Lengths, ShowNames, ShowTitles};
use moonreel_engine::service::EngineService;
use moonreel_engine::{Engine, Shows};
use moonreel_player::{Player, ShowExtras};
use moonreel_storage::StoredSegment;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

use crate::events::{LIBRARY_CHANGED_EVENT, LibraryChanged, TOAST_EVENT};

/// What the page has to be told.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Library(AnilistId),
    Toast(Toast),
}

pub type Changes = mpsc::UnboundedReceiver<Change>;

pub struct Identity {
    catalog: Arc<Catalog>,
    running: OnceLock<Running>,
    changes: mpsc::UnboundedSender<Change>,
}

/// Each of them holds the [`Identity`], so it must not keep them alive.
struct Running {
    engine: Weak<EngineService>,
    player: Weak<Player>,
    downloads: Weak<Downloads>,
}

impl Identity {
    pub fn new(catalog: Arc<Catalog>) -> (Arc<Self>, Changes) {
        let (changes, told) = mpsc::unbounded_channel();
        let identity = Self {
            catalog,
            running: OnceLock::new(),
            changes,
        };
        (Arc::new(identity), told)
    }

    /// The engine has to be there before the others, and this before the engine.
    pub fn join(
        &self,
        engine: &Arc<EngineService>,
        player: &Arc<Player>,
        downloads: &Arc<Downloads>,
    ) {
        let running = Running {
            engine: Arc::downgrade(engine),
            player: Arc::downgrade(player),
            downloads: Arc::downgrade(downloads),
        };
        // Only ever called once, by the start.
        let _ = self.running.set(running);
    }

    fn tell(&self, change: Change) {
        // Nobody listens any more when the app ends.
        let _ = self.changes.send(change);
    }
}

#[async_trait::async_trait]
impl Shows for Identity {
    async fn titles(&self, show: AnilistId) -> Vec<String> {
        self.catalog.titles_of(show).await
    }

    async fn find(&self, show: AnilistId, titles: &[String]) -> Option<usize> {
        self.catalog.find_among(show, titles).await
    }

    async fn correct(&self, from: AnilistId, to: AnilistId, show: &SourceShow) {
        // The episode plays all the same, and the next resolve tries again.
        if let Err(error) = self.catalog.correct(from, to, show, self).await {
            tracing::error!(%error, "a wrong match could not be corrected");
        }
    }
}

#[async_trait::async_trait]
impl ShowExtras for Identity {
    async fn skip_times(
        &self,
        show: AnilistId,
        episode: &EpisodeNumber,
        duration: Option<f64>,
    ) -> Vec<StoredSegment> {
        self.catalog.skip_segments(show, episode, duration).await
    }

    async fn episode_length(&self, show: AnilistId) -> Option<f64> {
        episode_length(&self.catalog, show).await
    }

    async fn poster(&self, show: AnilistId) -> Option<PathBuf> {
        self.catalog.poster_file(show).await
    }
}

#[async_trait::async_trait]
impl ShowNames for Identity {
    async fn titles(&self, show: AnilistId) -> ShowTitles {
        let title = self.catalog.stored_title(show).await;
        let title = title.unwrap_or_else(|error| {
            tracing::warn!(%error, "a download has no title");
            String::new()
        });
        let known = self.catalog.show(show).await.ok();
        let Some(info) = known.and_then(|known| known.info) else {
            return ShowTitles {
                title,
                ..ShowTitles::default()
            };
        };
        let year = info.data.season_year.and_then(|year| year.try_into().ok());
        let start = info.data.start_date.as_deref();
        ShowTitles {
            title,
            romaji: info.data.title_romaji,
            english: info.data.title_english,
            year: year.or_else(|| start?.get(..4)?.parse().ok()),
        }
    }

    async fn lengths(&self, show: AnilistId, episode: &EpisodeNumber) -> Lengths {
        Lengths {
            exact: self.catalog.known_length(show, episode).await,
            usual: episode_length(&self.catalog, show).await,
        }
    }
}

/// In seconds.
async fn episode_length(catalog: &Catalog, show: AnilistId) -> Option<f64> {
    let minutes = catalog.episode_minutes(show).await?;
    Some(f64::from(minutes) * 60.0)
}

impl Moves for Identity {
    async fn moving(&self, from: WantedShow, to: AnilistId, title: Option<String>) {
        let player = self
            .running
            .get()
            .and_then(|running| running.player.upgrade());
        if let Some(player) = player {
            player.moved(from, to, title).await;
        }
    }

    fn moved(&self, shows: &[AnilistId], replaced: Option<AnilistId>) {
        let running = self.running.get();
        let engine = running.and_then(|running| running.engine.upgrade());
        // Before anyone asks for an address or a list again.
        if let Some(engine) = &engine {
            shows.iter().for_each(|id| engine.forget_show(*id));
        }
        if let Some(downloads) = running.and_then(|running| running.downloads.upgrade()) {
            downloads.moved(shows, replaced);
        }
        shows.iter().for_each(|id| self.tell(Change::Library(*id)));
    }

    fn readdressed(&self, show: AnilistId, by_user: bool) {
        let running = self.running.get();
        if let Some(downloads) = running.and_then(|running| running.downloads.upgrade()) {
            downloads.readdressed(show, by_user);
        }
    }

    fn corrected(&self, title: String) {
        let code = "catalog.matched";
        self.tell(Change::Toast(Toast {
            code: code.into(),
            params: CommandError::new(code).with_param("title", title).params,
            level: ToastLevel::Info,
        }));
    }
}

/// The engine as the catalog sees it, to learn the ID of a show.
pub struct Naming<'a>(pub &'a EngineService);

impl Source for Naming<'_> {
    async fn episodes(
        &self,
        show: LocalId,
        mode: Mode,
    ) -> Result<Vec<EpisodeNumber>, CommandError> {
        let address = self.0.source_ref(WantedShow::Local(show), mode).await?;
        Ok(self.0.episodes(None, &address, mode).await?)
    }

    async fn resolve(
        &self,
        show: LocalId,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> Result<Option<AnilistId>, CommandError> {
        let address = self.0.source_ref(WantedShow::Local(show), mode).await?;
        Ok(self
            .0
            .resolve(None, &address, episode, mode)
            .await?
            .anilist_id)
    }
}

pub fn forward_events(app: &AppHandle, mut changes: Changes) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(change) = changes.recv().await {
            // An event that cannot be sent has no page to reach.
            let _ = match change {
                Change::Library(anilist_id) => {
                    let changed = LibraryChanged {
                        anilist_id: Some(anilist_id),
                    };
                    app.emit(LIBRARY_CHANGED_EVENT, changed)
                }
                Change::Toast(toast) => app.emit(TOAST_EVENT, toast),
            };
        }
    });
}
