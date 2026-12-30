// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use moonreel_common::http::{Connection, HttpClient};
use moonreel_common::ids::AnilistId;
use moonreel_storage::settings::{SettingsDefaults, SettingsStore};
use moonreel_storage::{Database, Picture, ShowData};
use tempfile::TempDir;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::{FrameRoute, ImageCache, ImageRoute, key, sniff};

#[test]
fn a_route_holds_an_id_and_a_known_width_only() {
    let route = |id, picture, width| {
        Some(ImageRoute {
            id: AnilistId(id),
            picture,
            width,
        })
    };
    for width in [160, 240, 320, 480] {
        let asked = format!("cover/7/{width}");
        assert_eq!(ImageRoute::parse(&asked), route(7, Picture::Cover, width));
    }
    for width in [960, 1920] {
        let asked = format!("banner/7/{width}");
        assert_eq!(ImageRoute::parse(&asked), route(7, Picture::Banner, width));
    }
    for width in [320, 640] {
        let asked = format!("episode-thumb/7/{width}");
        assert_eq!(
            FrameRoute::parse(&asked),
            Some(FrameRoute { file: 7, width })
        );
        assert_eq!(ImageRoute::parse(&asked), None);
    }

    for refused in [
        "",
        "cover",
        "cover/7",
        "cover//160",
        "cover/-1/160",
        "cover/+1/160",
        "cover/7.0/160",
        "cover/4294967296/160",
        "cover/7/large",
        "cover/7/161",
        "cover/7/0160",
        "cover/7/+160",
        "cover/7/960",
        "cover/7/160/",
        "cover/7/160/x",
        "banner/7",
        "banner/7/160",
        "banner/..",
        "cover/../../secret",
        "cover/7/160?size=1",
        "https://example.invalid/a.jpg",
        "cover%2F7%2F160",
        "/cover/7/160",
        "episode-thumb/7",
        "episode-thumb/-7/320",
        "episode-thumb/7/160",
        "episode-thumb/99999999999999999999/320",
    ] {
        assert_eq!(ImageRoute::parse(refused), None, "{refused:?}");
        assert_eq!(FrameRoute::parse(refused), None, "{refused:?}");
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
    let defaults = SettingsDefaults { pre_release: true };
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
        extra: Default::default(),
    };
    database.put_show(&show, 1).await.unwrap();
    let route = ImageRoute {
        id,
        picture: Picture::Cover,
        width: 160,
    };
    let key = key(route.picture, id);

    let download = images.download_of(&key);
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
    assert_eq!(database.image(&key).await.unwrap(), None);
    assert!(server.received_requests().await.unwrap().is_empty());
}

/// The cache folder can be a link to a folder with other things in it.
#[tokio::test]
async fn only_what_has_the_shape_of_a_picture_of_moonreels_is_swept() {
    let folder = TempDir::new().unwrap();
    let database = Database::open(&folder.path().join("moonreel.db"))
        .await
        .unwrap();
    let defaults = SettingsDefaults { pre_release: true };
    let settings = SettingsStore::load(database.clone(), defaults)
        .await
        .unwrap();
    let images = ImageCache::new(
        database,
        Arc::new(settings),
        Connection::new(None),
        folder.path().join("images"),
    );
    let at = |path: &str| folder.path().join(path);
    let file = |path: &str| {
        std::fs::create_dir_all(at(path).parent().unwrap()).unwrap();
        std::fs::write(at(path), "a file").unwrap();
    };
    let zeros = "0".repeat(62);
    let mine = [
        "images/holiday.jpg".to_owned(),
        "images/2024/photo.jpg".to_owned(),
        "images/ab/holiday.jpg".to_owned(),
        "images/ab/moonreel-notes.txt".to_owned(),
        "images/assets/holiday.jpg".to_owned(),
        "images/ep-thumbs/holiday.jpg".to_owned(),
        // Named as a picture of another folder.
        format!("images/cd/ab{zeros}"),
        // Behind a link, which leads out of the cache.
        format!("outside/ef{zeros}"),
    ];
    let moonreels = [
        format!("images/ab/ab{zeros}"),
        "images/ab/moonreel-Ab12Cd".to_owned(),
        // Of version 0.1.
        format!("images/assets/ab{zeros}"),
        "images/ep-thumbs/12.jpg".to_owned(),
        "images/ep-thumbs/12.jpg.3.part".to_owned(),
    ];
    for path in mine.iter().chain(&moonreels) {
        file(path);
    }
    std::os::unix::fs::symlink(at("outside"), at("images/ef")).unwrap();

    images.sweep().await;
    for path in &moonreels {
        assert!(!at(path).exists(), "{path} is still there");
    }
    images.clear().await.unwrap();

    let gone: Vec<&String> = mine.iter().filter(|path| !at(path).exists()).collect();
    assert_eq!(gone, Vec::<&String>::new());
}
