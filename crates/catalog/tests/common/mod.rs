// SPDX-License-Identifier: GPL-3.0-or-later

//! A catalog whose AniList is a mock server on this machine.

#![allow(clippy::unwrap_used)]
#![allow(dead_code, reason = "each test binary uses its own part of this")]

use std::net::SocketAddr;
use std::sync::Arc;

use moonreel_catalog::{Catalog, CatalogParts};
use moonreel_common::http::HttpClient;
use moonreel_common::ids::{AnilistId, EpisodeNumber, SourceRef, SourceRefKind, SourceShow};
use moonreel_storage::settings::{SettingsDefaults, SettingsStore};
use moonreel_storage::{
    Database, GroupKind, MediaFileKind, NewLocalGroup, NewLocalMediaFile, ShowData,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\nmade-up picture";

pub struct World {
    pub server: MockServer,
    pub database: Database,
    pub settings: Arc<SettingsStore>,
    pub catalog: Catalog,
    pub folder: TempDir,
}

impl World {
    pub async fn new() -> Self {
        let server = MockServer::start().await;
        let folder = TempDir::new().unwrap();
        let database = Database::open(&folder.path().join("moonreel.db"))
            .await
            .unwrap();
        let defaults = SettingsDefaults { pre_release: true };
        let settings = SettingsStore::load(database.clone(), defaults)
            .await
            .unwrap();
        let settings = Arc::new(settings);
        let catalog = catalog(&database, &settings, &folder, *server.address());
        Self {
            server,
            database,
            settings,
            catalog,
            folder,
        }
    }

    /// The catalog of a later run: what it keeps in memory is gone.
    pub fn restarted(&self) -> Catalog {
        self.with(&self.database)
    }

    /// The same catalog over another connection to its database.
    pub fn with(&self, database: &Database) -> Catalog {
        catalog(
            database,
            &self.settings,
            &self.folder,
            *self.server.address(),
        )
    }

    /// Every query gets this `data`.
    pub async fn answers(&self, data: Value) {
        self.answers_with(ResponseTemplate::new(200).set_body_json(json!({ "data": data })))
            .await;
    }

    pub async fn answers_with(&self, response: ResponseTemplate) {
        Mock::given(method("POST"))
            .and(path("/graphql"))
            .respond_with(response)
            .mount(&self.server)
            .await;
    }

    /// Every query gets this `data`, but only once the test says so.
    pub async fn answers_when_told(&self, data: Value) -> Held {
        let (arrived, arrivals) = unbounded_channel();
        let (release, released) = std::sync::mpsc::channel();
        let holding = Holding {
            answer: ResponseTemplate::new(200).set_body_json(json!({ "data": data })),
            arrived,
            released: std::sync::Mutex::new(released),
        };
        Mock::given(method("POST"))
            .and(path("/graphql"))
            .respond_with(holding)
            .mount(&self.server)
            .await;
        Held { arrivals, release }
    }

    /// A file of an episode of a show, found at `added`.
    pub async fn on_disk(&self, id: AnilistId, episode: &str, added: i64) {
        let database = &self.database;
        let root = match database.library_roots().await.unwrap().first() {
            Some(root) => root.id,
            None => {
                let root = database.add_library_root("/shows", "Shows").await;
                root.unwrap().id
            }
        };
        let name = format!("{}/{episode}", id.0);
        let group = NewLocalGroup {
            root_id: root,
            rel_path: name.clone(),
            parsed_title: name.clone(),
            parsed_season: None,
            parsed_part: None,
            parsed_year: None,
            inferred_kind: GroupKind::Series,
        };
        let group = database.upsert_local_group(&group, added).await.unwrap();
        let file = NewLocalMediaFile {
            group_id: group.id,
            anilist_id: Some(id),
            path: format!("/shows/{name}"),
            size_bytes: 1,
            mtime_unix: 1,
            episode: Some(EpisodeNumber(episode.into())),
            kind: MediaFileKind::Episode,
            variant: None,
            sidecar_path: None,
            resolution: None,
            audio_tags: None,
            video_codec: None,
            release_group: None,
        };
        database.upsert_local_file(&file, added).await.unwrap();
    }

    /// The bodies of the queries that arrived.
    pub async fn queries(&self) -> Vec<Value> {
        let requests = self.server.received_requests().await.unwrap();
        requests
            .iter()
            .filter(|request| request.url.path() == "/graphql")
            .map(|request| serde_json::from_slice(&request.body).unwrap())
            .collect()
    }
}

struct Holding {
    answer: ResponseTemplate,
    arrived: UnboundedSender<()>,
    released: std::sync::Mutex<std::sync::mpsc::Receiver<()>>,
}

impl Respond for Holding {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        // Both fail only when the test is over.
        let _ = self.arrived.send(());
        let _ = self.released.lock().unwrap().recv();
        self.answer.clone()
    }
}

/// A query AniList has got and not answered yet.
pub struct Held {
    arrivals: UnboundedReceiver<()>,
    release: std::sync::mpsc::Sender<()>,
}

impl Held {
    pub async fn arrived(&mut self) {
        self.arrivals.recv().await.unwrap();
    }

    pub fn release(&self) {
        self.release.send(()).unwrap();
    }
}

/// The same show under other titles.
/// A catalog that asks the server at `address` and nobody else.
pub fn catalog(
    database: &Database,
    settings: &Arc<SettingsStore>,
    folder: &TempDir,
    address: SocketAddr,
) -> Catalog {
    Catalog::new(CatalogParts {
        database: database.clone(),
        settings: settings.clone(),
        http: Some(HttpClient::for_tests(&address.to_string()).unwrap()),
        endpoint: format!("http://{address}/graphql"),
        aniskip: format!("http://{address}"),
        kitsu: format!("http://{address}"),
        limiter: moonreel_common::limiter::Limiter::default(),
        images: folder.path().join("images"),
    })
}

pub fn titled(id: u32, romaji: &str) -> Value {
    let mut show = media(id);
    show["title"] = json!({ "romaji": romaji, "english": null, "native": null });
    show
}

/// A show as it is stored, with nothing but its title.
pub fn stored_show(id: AnilistId, romaji: &str) -> ShowData {
    ShowData {
        anilist_id: id,
        mal_id: None,
        title_romaji: Some(romaji.into()),
        title_english: None,
        title_native: None,
        synonyms: Vec::new(),
        format: None,
        status: None,
        episodes_total: None,
        duration_min: None,
        season: None,
        season_year: None,
        start_date: None,
        end_date: None,
        genres: Vec::new(),
        score: None,
        synopsis: None,
        cover_url: None,
        cover_url_extra_large: None,
        cover_color: None,
        banner_url: None,
        next_airing_episode: None,
        next_airing_at: None,
        relations: Vec::new(),
        extra: Default::default(),
    }
}

pub fn fallback_result(query: &str, index: u32, title: &str) -> SourceShow {
    SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Fallback {
                query: query.into(),
                index,
                title: title.into(),
            },
        },
        title: title.into(),
        anilist_id: None,
        local_id: None,
        mal_id: None,
    }
}

/// A show as AniList answers it.
pub fn media(id: u32) -> Value {
    json!({
        "id": id,
        "idMal": id + 1000,
        "title": { "romaji": "Tou no Hi", "english": "Lighthouse", "native": null },
        "synonyms": [],
        "format": "TV",
        "status": "FINISHED",
        "episodes": 12,
        "duration": 24,
        "season": "FALL",
        "seasonYear": 2026,
        "averageScore": 81,
        "genres": ["Drama"],
        "coverImage": { "large": null, "extraLarge": null, "color": "#1a2b3c" },
        "nextAiringEpisode": null,
        "isAdult": false
    })
}
