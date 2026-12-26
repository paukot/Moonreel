// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use moonreel_common::http::HttpClient;
use moonreel_common::ids::AnilistId;
use moonreel_storage::settings::{SettingsDefaults, SettingsStore};
use moonreel_storage::{Database, Picture, ShowData};
use tempfile::TempDir;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::{ImageCache, ImageRoute, sniff};
use crate::connection::Connection;

#[test]
fn a_route_holds_an_id_and_a_size_only() {
    let route = |id, picture| {
        Some(ImageRoute {
            id: AnilistId(id),
            picture,
        })
    };
    assert_eq!(ImageRoute::parse("cover/7/large"), route(7, Picture::Cover));
    assert_eq!(
        ImageRoute::parse("cover/7/extra_large"),
        route(7, Picture::CoverExtraLarge)
    );
    assert_eq!(ImageRoute::parse("banner/7"), route(7, Picture::Banner));

    for refused in [
        "",
        "cover",
        "cover/7",
        "cover//large",
        "cover/-1/large",
        "cover/+1/large",
        "cover/7.0/large",
        "cover/4294967296/large",
        "cover/7/huge",
        "cover/7/large/",
        "cover/7/large/x",
        "banner/7/large",
        "banner/..",
        "cover/../../secret",
        "cover/7/large?size=1",
        "https://example.invalid/a.jpg",
        "cover%2F7%2Flarge",
        "/cover/7/large",
    ] {
        assert_eq!(ImageRoute::parse(refused), None, "{refused:?}");
    }
}

#[test]
fn a_picture_is_known_by_how_it_begins() {
    for (bytes, mime) in [
        (&b"\xFF\xD8\xFF\xE0rest"[..], Some("image/jpeg")),
        (b"\x89PNG\r\n\x1a\nrest", Some("image/png")),
        (b"GIF89arest", Some("image/gif")),
        (b"RIFF\0\0\0\0WEBPrest", Some("image/webp")),
        (b"\0\0\0\x20ftypavifrest", Some("image/avif")),
        (b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>", None),
        (b"<!doctype html>", None),
        (b"RIFF", None),
        (b"", None),
    ] {
        assert_eq!(sniff(bytes), mime, "{bytes:?}");
    }
}

#[tokio::test]
async fn a_request_that_waited_while_its_show_was_removed_stores_nothing() {
    let id = AnilistId(7);
    let server = MockServer::start().await;
    let png = ResponseTemplate::new(200).set_body_bytes(b"\x89PNG\r\n\x1a\n");
    Mock::given(method("GET"))
        .respond_with(png)
        .mount(&server)
        .await;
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
    let client = HttpClient::for_tests(&server.address().to_string()).unwrap();
    let images = ImageCache::new(
        database.clone(),
        Arc::new(settings),
        Connection::new(Some(client)),
        folder.path().join("images"),
    );
    let show = ShowData {
        anilist_id: id,
        mal_id: None,
        title_romaji: None,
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
        cover_url: Some(format!("{}/cover.png", server.uri())),
        cover_url_extra_large: None,
        cover_color: None,
        banner_url: None,
        next_airing_episode: None,
        next_airing_at: None,
        relations: Vec::new(),
    };
    database.put_show(&show, 1).await.unwrap();
    let route = ImageRoute {
        id,
        picture: Picture::Cover,
    };

    let download = images.download_of(&route.key());
    let held = download.lock().await;
    let removal = async {
        // The request has read the address and waits for its turn.
        while Arc::strong_count(&download) < 3 {
            tokio::task::yield_now().await;
        }
        database.forget_flagged(id, 2).await.unwrap();
        drop(held);
    };
    let (picture, ()) = tokio::join!(images.get(route), removal);

    assert!(picture.is_err());
    assert_eq!(database.image(&route.key()).await.unwrap(), None);
    assert!(server.received_requests().await.unwrap().is_empty());
}
