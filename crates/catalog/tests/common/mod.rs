// SPDX-License-Identifier: GPL-3.0-or-later

//! A catalog whose AniList is a mock server on this machine.

#![allow(clippy::unwrap_used)]
#![allow(dead_code, reason = "each test binary uses its own part of this")]

use std::sync::Arc;

use moonreel_catalog::{Catalog, CatalogParts};
use moonreel_common::http::HttpClient;
use moonreel_common::ids::{SourceRef, SourceRefKind, SourceShow};
use moonreel_storage::Database;
use moonreel_storage::settings::{SettingsDefaults, SettingsStore};
use serde_json::{Value, json};
use tempfile::TempDir;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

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
        let defaults = SettingsDefaults {
            downloads_folder: "/videos".into(),
            pre_release: true,
        };
        let settings = SettingsStore::load(database.clone(), defaults)
            .await
            .unwrap();
        let settings = Arc::new(settings);
        let catalog = Catalog::new(CatalogParts {
            database: database.clone(),
            settings: settings.clone(),
            http: Some(HttpClient::for_tests(&server.address().to_string()).unwrap()),
            endpoint: format!("{}/graphql", server.uri()),
            aniskip: server.uri(),
            images: folder.path().join("images"),
        });
        Self {
            server,
            database,
            settings,
            catalog,
            folder,
        }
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

/// The same show under other titles.
pub fn titled(id: u32, romaji: &str) -> Value {
    let mut show = media(id);
    show["title"] = json!({ "romaji": romaji, "english": null, "native": null });
    show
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
