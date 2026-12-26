// SPDX-License-Identifier: GPL-3.0-or-later

//! The show cache, the Home lists and the image cache.

#![allow(clippy::unwrap_used)]

mod common;

use moonreel_catalog::{CatalogError, ImageRoute};
use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::CachedImage;
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, ResponseTemplate};

use common::{PNG, World, media};

const SHOW: AnilistId = AnilistId(7);

/// A show whose posters the mock server has.
fn with_covers(world: &World, id: u32) -> Value {
    let mut show = media(id);
    show["coverImage"] = json!({
        "large": format!("{}/covers/{id}-large.png", world.server.uri()),
        "extraLarge": format!("{}/covers/{id}-extra.png", world.server.uri()),
        "color": "#1a2b3c"
    });
    show
}

fn route(text: &str) -> ImageRoute {
    ImageRoute::parse(text).unwrap()
}

async fn serves(world: &World, file: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(file))
        .respond_with(response)
        .mount(&world.server)
        .await;
}

fn picture() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_bytes(PNG)
}

/// How often the server was asked for pictures.
async fn downloads(world: &World) -> usize {
    let requests = world.server.received_requests().await.unwrap();
    requests
        .iter()
        .filter(|request| request.url.path() != "/graphql")
        .count()
}

/// The files of the image cache.
fn files(world: &World) -> usize {
    let folder = world.folder.path().join("images");
    let parts = std::fs::read_dir(folder).into_iter().flatten();
    parts
        .map(|part| std::fs::read_dir(part.unwrap().path()).unwrap().count())
        .sum()
}

/// A catalog that already knows one show with posters.
async fn knowing_the_show() -> World {
    let world = World::new().await;
    let show = with_covers(&world, SHOW.0);
    world.answers(json!({ "Media": show })).await;
    world.catalog.refresh_show(SHOW).await.unwrap();
    world
}

#[tokio::test]
async fn a_show_is_answered_from_the_cache_and_asked_only_when_it_is_old() {
    let world = World::new().await;
    world.answers(json!({ "Media": media(7) })).await;

    let before = world.catalog.show(SHOW).await.unwrap();
    assert_eq!(
        (before.info, before.fetched_at, before.stale),
        (None, None, true)
    );
    assert!(world.queries().await.is_empty());

    world.catalog.refresh_show(SHOW).await.unwrap();
    world.catalog.refresh_show(SHOW).await.unwrap();

    assert_eq!(world.queries().await.len(), 1);
    let after = world.catalog.show(SHOW).await.unwrap();
    assert!(!after.stale);
    assert!(after.fetched_at.unwrap() > 0);
    let info = after.info.unwrap();
    assert_eq!(info.data.title_english.as_deref(), Some("Lighthouse"));
    assert!(!info.poster);
}

#[tokio::test]
async fn an_adult_entry_is_not_stored_and_takes_what_was_stored_with_it() {
    let world = World::new().await;
    let show = with_covers(&world, SHOW.0);
    world.answers(json!({ "Media": show })).await;
    world.catalog.refresh_show(SHOW).await.unwrap();
    assert!(world.database.show(SHOW).await.unwrap().is_some());

    world.server.reset().await;
    let mut show = with_covers(&world, SHOW.0);
    show["isAdult"] = json!(true);
    world.answers(json!({ "Media": show })).await;
    // Old enough to be asked again.
    let stored = world.database.show(SHOW).await.unwrap().unwrap();
    world.database.put_show(&stored.data, 1).await.unwrap();
    world.catalog.refresh_show(SHOW).await.unwrap();

    assert_eq!(world.database.show(SHOW).await.unwrap(), None);
}

#[tokio::test]
async fn the_home_lists_are_kept_and_not_asked_for_again_while_fresh() {
    let world = World::new().await;
    world
        .answers(json!({
            "trending": { "media": [media(2), media(1)] },
            "season": { "media": [media(1)] }
        }))
        .await;
    let before = world.catalog.home().await.unwrap();
    assert!(before.trending.stale && before.season.stale);
    assert!(before.trending.shows.is_empty());

    world.catalog.refresh_home().await.unwrap();
    world.catalog.refresh_home().await.unwrap();

    assert_eq!(world.queries().await.len(), 1);
    let home = world.catalog.home().await.unwrap();
    assert!(!home.trending.stale && !home.season.stale);
    assert!(home.trending.fetched_at.is_some());
    let ids: Vec<_> = home
        .trending
        .shows
        .iter()
        .map(|show| show.data.anilist_id.0)
        .collect();
    assert_eq!(ids, [2, 1]);
    assert_eq!(home.season.shows.len(), 1);
}

#[tokio::test]
async fn a_picture_is_fetched_once_and_then_comes_from_the_cache() {
    let world = knowing_the_show().await;
    serves(&world, "/covers/7-extra.png", picture()).await;
    let asked = route("cover/7/extra_large");

    let first = world.catalog.image(asked).await.unwrap();
    // The server has nothing more to say: the network is off.
    world.server.reset().await;
    let second = world.catalog.image(asked).await.unwrap();

    assert_eq!(first, second);
    assert_eq!((first.mime, first.bytes.as_slice()), ("image/png", PNG));
    assert_eq!(files(&world), 1);
}

#[tokio::test]
async fn requests_for_one_picture_share_one_download() {
    let world = knowing_the_show().await;
    let slow = picture().set_delay(std::time::Duration::from_millis(100));
    serves(&world, "/covers/7-large.png", slow).await;
    let asked = route("cover/7/large");
    let catalog = &world.catalog;

    let (a, b, c) = tokio::join!(
        catalog.image(asked),
        catalog.image(asked),
        catalog.image(asked)
    );

    assert!(a.is_ok() && b.is_ok() && c.is_ok());
    assert_eq!(downloads(&world).await, 1);
}

#[tokio::test]
async fn what_is_no_picture_is_too_large_or_is_not_there_is_refused_and_not_kept() {
    let too_large = ResponseTemplate::new(200).set_body_bytes(vec![0xFF; 8 * 1024 * 1024 + 1]);
    for response in [
        ResponseTemplate::new(200).set_body_raw("<html></html>", "image/png"),
        too_large,
        ResponseTemplate::new(404),
    ] {
        let world = knowing_the_show().await;
        serves(&world, "/covers/7-large.png", response).await;

        let result = world.catalog.image(route("cover/7/large")).await;

        assert!(matches!(result, Err(CatalogError::Image(_))));
        assert_eq!(files(&world), 0);
    }
}

#[tokio::test]
async fn a_redirect_out_of_the_allowed_hosts_is_not_followed() {
    let world = knowing_the_show().await;
    let away = ResponseTemplate::new(302).insert_header("location", "https://example.com/a.png");
    serves(&world, "/covers/7-large.png", away).await;

    let result = world.catalog.image(route("cover/7/large")).await;

    let error = result.unwrap_err().to_string();
    assert!(error.contains("loaded"), "{error}");
    assert_eq!(files(&world), 0);
}

#[tokio::test]
async fn a_show_without_data_has_no_picture_and_nothing_is_asked() {
    let world = World::new().await;

    let result = world.catalog.image(route("cover/7/large")).await;

    assert!(matches!(result, Err(CatalogError::Image(_))));
    assert_eq!(downloads(&world).await, 0);
}

#[tokio::test]
async fn the_picture_used_longest_ago_goes_when_the_cache_is_full() {
    let world = knowing_the_show().await;
    serves(&world, "/covers/7-large.png", picture()).await;
    // Two rows that together with a third are over the limit of 500 MB.
    for (key, used) in [("banner:1", 1), ("banner:2", 2)] {
        world
            .database
            .put_image(&CachedImage {
                key: key.into(),
                url: key.into(),
                file: format!("aa/{}", key.replace(':', "-")),
                bytes: 300 * 1024 * 1024,
                last_used_at: used,
            })
            .await
            .unwrap();
    }
    let folder = world.folder.path().join("images").join("aa");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("banner-1"), PNG).unwrap();
    std::fs::write(folder.join("banner-2"), PNG).unwrap();

    world.catalog.image(route("cover/7/large")).await.unwrap();

    assert_eq!(world.database.image("banner:1").await.unwrap(), None);
    assert!(world.database.image("banner:2").await.unwrap().is_some());
    assert!(
        world
            .database
            .image("cover:7:large")
            .await
            .unwrap()
            .is_some()
    );
    assert!(!folder.join("banner-1").exists());
    assert!(folder.join("banner-2").exists());
}

#[tokio::test]
async fn a_damaged_file_is_fetched_again_and_replaced() {
    let world = knowing_the_show().await;
    serves(&world, "/covers/7-large.png", picture()).await;
    let asked = route("cover/7/large");
    world.catalog.image(asked).await.unwrap();
    let row = world
        .database
        .image("cover:7:large")
        .await
        .unwrap()
        .unwrap();
    let file = world.folder.path().join("images").join(&row.file);
    std::fs::write(&file, "cut off").unwrap();

    let image = world.catalog.image(asked).await.unwrap();

    assert_eq!(image.bytes, PNG);
    assert_eq!(std::fs::read(&file).unwrap(), PNG);
    assert_eq!(downloads(&world).await, 2);
}

#[tokio::test]
async fn the_start_removes_old_shows_and_files_that_nothing_names() {
    let world = knowing_the_show().await;
    serves(&world, "/covers/7-large.png", picture()).await;
    world.catalog.image(route("cover/7/large")).await.unwrap();
    let left = world.folder.path().join("images").join("aa");
    std::fs::create_dir_all(&left).unwrap();
    std::fs::write(left.join(".tmp-left"), "half").unwrap();
    let stored = world.database.show(SHOW).await.unwrap().unwrap();
    let long_ago = unix_now() - 91 * 24 * 3600;
    let mut old = stored.data.clone();
    old.anilist_id = AnilistId(8);
    world.database.put_show(&old, long_ago).await.unwrap();

    world.catalog.tidy().await;

    assert_eq!(files(&world), 1);
    assert!(!left.join(".tmp-left").exists());
    assert!(world.database.show(SHOW).await.unwrap().is_some());
    assert_eq!(world.database.show(AnilistId(8)).await.unwrap(), None);
}
