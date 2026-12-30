// SPDX-License-Identifier: GPL-3.0-or-later

//! The show cache, the Home lists and the image cache.

#![allow(clippy::unwrap_used)]

mod common;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};

use moonreel_catalog::anilist::Priority;
use moonreel_catalog::{CatalogError, CatalogRow, FrameRoute, ImageRoute, RowId, ShowCard};
use moonreel_common::http::HttpClient;
use moonreel_common::ids::{AnilistId, SourceRef, SourceRefKind, SourceShow};
use moonreel_common::time::unix_now;
use moonreel_storage::{CachedImage, LibraryStatus};
use serde_json::{Value, json};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, ResponseTemplate};

use common::{PNG, World, media, stored_show};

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
    let world = knowing_the_show().await;
    serves(&world, "/covers/7-extra.png", picture()).await;
    let asked = route("cover/7/160");
    world.catalog.image(asked).await.unwrap();
    assert_eq!(files(&world), 1);

    world.server.reset().await;
    let mut show = with_covers(&world, SHOW.0);
    show["isAdult"] = json!(true);
    world.answers(json!({ "Media": show })).await;
    // Old enough to be asked again.
    let stored = world.database.show(SHOW).await.unwrap().unwrap();
    world.database.put_show(&stored.data, 1).await.unwrap();
    world.catalog.refresh_show(SHOW).await.unwrap();

    assert_eq!(world.database.show(SHOW).await.unwrap(), None);
    let row = world.database.image("cover:7").await.unwrap();
    assert_eq!(row, None);
    assert_eq!(files(&world), 0);
}

const LISTS: [RowId; 2] = [RowId::Trending, RowId::Season];

async fn lists(world: &World) -> [CatalogRow; 2] {
    let rows = world.catalog.rows(&LISTS).await.unwrap();
    rows.try_into().unwrap()
}

async fn refresh_lists(world: &World) {
    let asked = world.catalog.refresh_rows(&LISTS, Priority::Visible);
    asked.await.unwrap();
}

fn shown(card: &ShowCard) -> u32 {
    card.show.anilist_id.0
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
    let [trending, season] = lists(&world).await;
    assert!(trending.stale && season.stale);
    assert!(trending.shows.is_empty());

    refresh_lists(&world).await;
    refresh_lists(&world).await;

    assert_eq!(world.queries().await.len(), 1);
    let [trending, season] = lists(&world).await;
    assert!(!trending.stale && !season.stale);
    assert!(trending.fetched_at.is_some());
    let ids: Vec<_> = trending.shows.iter().map(shown).collect();
    assert_eq!(ids, [2, 1]);
    assert_eq!(season.shows.len(), 1);
}

#[tokio::test]
async fn a_row_that_only_a_search_knows_is_not_listed_on_home() {
    let world = World::new().await;
    world
        .answers(json!({
            "trending": { "media": [media(2), media(1)] },
            "season": { "media": [] }
        }))
        .await;
    refresh_lists(&world).await;
    // As after AniList flagged it: the row went, and a search of the source found it again.
    world
        .database
        .forget_flagged(AnilistId(1), 2)
        .await
        .unwrap();
    let found = SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge { token: "t".into() },
        },
        title: "Title of the source".into(),
        anilist_id: Some(AnilistId(1)),
        local_id: None,
        mal_id: None,
    };
    world.database.remember_shows(&[found], 1).await.unwrap();

    let [trending, _] = lists(&world).await;

    let ids: Vec<_> = trending.shows.iter().map(shown).collect();
    assert_eq!(ids, [2]);
}

#[tokio::test]
async fn a_picture_is_fetched_once_and_then_comes_from_the_cache() {
    let world = knowing_the_show().await;
    serves(&world, "/covers/7-extra.png", picture()).await;
    let asked = route("cover/7/160");

    let first = world.catalog.image(asked).await.unwrap();
    // The server has nothing more to say: the network is off.
    world.server.reset().await;
    let second = world.catalog.image(asked).await.unwrap();

    assert_eq!(first, second);
    assert_eq!((first.mime, first.bytes.as_slice()), ("image/png", PNG));
    assert_eq!(files(&world), 1);
}

/// A poster as AniList has them, which wiremock's made-up one is not.
fn real_poster() -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(460, 650, image::Rgb([200, 40, 40]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

fn wide(image: &moonreel_catalog::Image) -> u32 {
    image::load_from_memory(&image.bytes).unwrap().width()
}

#[tokio::test]
async fn a_picture_is_handed_out_in_the_width_asked_for_after_one_download() {
    let world = knowing_the_show().await;
    let poster = ResponseTemplate::new(200).set_body_bytes(real_poster());
    serves(&world, "/covers/7-extra.png", poster).await;
    let catalog = &world.catalog;

    let (small, again, larger, whole) = tokio::join!(
        catalog.image(route("cover/7/160")),
        catalog.image(route("cover/7/160")),
        catalog.image(route("cover/7/320")),
        catalog.image(route("cover/7/480")),
    );

    let small = small.unwrap();
    assert_eq!((wide(&small), small.mime), (160, "image/jpeg"));
    assert_eq!(again.unwrap(), small);
    assert_eq!(wide(&larger.unwrap()), 320);
    // The original is not that wide, and is not made larger or kept a second time.
    assert_eq!(whole.unwrap().bytes, real_poster());
    assert_eq!(downloads(&world).await, 1);
    assert_eq!(files(&world), 3);
    // Each counts towards the limit.
    let mut size = 0;
    for key in ["cover:7", "cover:7:160", "cover:7:320"] {
        size += world.database.image(key).await.unwrap().unwrap().bytes;
    }
    assert_eq!(world.database.images_size().await.unwrap(), size);

    // With the show, all of them go.
    let mut adult = media(SHOW.0);
    adult["isAdult"] = json!(true);
    world.server.reset().await;
    world.answers(json!({ "Media": adult })).await;
    let mut old = world.database.show(SHOW).await.unwrap().unwrap().data;
    old.synopsis = None;
    world.database.put_show(&old, 1).await.unwrap();
    world.catalog.refresh_show(SHOW).await.unwrap();
    assert_eq!(files(&world), 0);
    assert_eq!(world.database.images_size().await.unwrap(), 0);
}

#[tokio::test]
async fn a_frame_is_taken_once_for_each_content_of_its_file() {
    let world = World::new().await;
    let taken = std::cell::Cell::new(0);
    let take = async || {
        taken.set(taken.get() + 1);
        Some(real_poster())
    };
    let route = |width: u32| FrameRoute::parse(&format!("episode-thumb/5/{width}")).unwrap();
    let catalog = &world.catalog;

    let narrow = catalog.frame(route(320), "10:1", take()).await.unwrap();
    assert_eq!(wide(&narrow), 320);
    catalog.frame(route(320), "10:1", take()).await.unwrap();
    catalog.frame(route(640), "10:1", take()).await.unwrap();
    assert_eq!((taken.get(), files(&world)), (1, 2));

    // The file is another one now: nothing of the one before stays once both are asked for.
    catalog.frame(route(320), "11:2", take()).await.unwrap();
    assert_eq!((taken.get(), files(&world)), (2, 2));

    // Without a tool to take one, there is none, and it is tried again.
    let none = catalog.frame(route(320), "12:3", async { None }).await;
    assert!(matches!(none, Err(CatalogError::Image(_))));
}

#[tokio::test]
async fn a_poster_is_handed_out_as_its_file_in_the_cache() {
    let world = knowing_the_show().await;
    assert_eq!(world.catalog.poster_file(AnilistId(99)).await, None);
    serves(&world, "/covers/7-extra.png", picture()).await;

    let file = world.catalog.poster_file(SHOW).await.unwrap();

    assert!(file.starts_with(world.folder.path().join("images")));
    assert_eq!(std::fs::read(file).unwrap(), PNG);
}

#[tokio::test]
async fn requests_for_one_picture_share_one_download() {
    let world = knowing_the_show().await;
    let slow = picture().set_delay(std::time::Duration::from_millis(100));
    serves(&world, "/covers/7-extra.png", slow).await;
    let asked = route("cover/7/160");
    let catalog = &world.catalog;

    let (a, b, c) = tokio::join!(
        catalog.image(asked),
        catalog.image(asked),
        catalog.image(asked)
    );

    assert!(a.is_ok() && b.is_ok() && c.is_ok());
    assert_eq!(downloads(&world).await, 1);
}

/// Why the card cover of the show was refused, which also keeps nothing.
async fn refusal(world: &World) -> String {
    let result = world.catalog.image(route("cover/7/160")).await;
    let error = result.unwrap_err();
    assert!(matches!(error, CatalogError::Image(_)));
    assert_eq!(files(world), 0);
    error.to_string()
}

#[tokio::test]
async fn what_is_no_picture_or_is_not_there_is_refused_and_not_kept() {
    let page = ResponseTemplate::new(200).set_body_raw("<html></html>", "image/png");
    for (response, why) in [
        (page, "not a picture"),
        (ResponseTemplate::new(404), "HTTP 404"),
    ] {
        let world = knowing_the_show().await;
        serves(&world, "/covers/7-extra.png", response).await;

        let error = refusal(&world).await;

        assert!(error.contains(why), "{error}");
    }
}

/// A picture one byte over the limit, which starts as a picture does.
fn oversized() -> Vec<u8> {
    let mut bytes = PNG.to_vec();
    bytes.resize(8 * 1024 * 1024 + 1, 0);
    bytes
}

/// A server that sends the oversized picture in chunks and so names no length, which
/// wiremock does not do.
fn server_that_names_no_length() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let asked = stream.read(&mut [0; 4096]).unwrap();
        assert!(asked > 0);
        let body = oversized();
        let head = format!(
            "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n{:x}\r\n",
            body.len()
        );
        // The client gives up on the way, so a write may fail.
        let _ = stream
            .write_all(head.as_bytes())
            .and_then(|()| stream.write_all(&body))
            .and_then(|()| stream.write_all(b"\r\n0\r\n\r\n"));
    });
    address
}

#[tokio::test]
async fn a_picture_over_the_limit_is_refused_when_its_length_is_named() {
    let world = knowing_the_show().await;
    let response = ResponseTemplate::new(200).set_body_bytes(oversized());
    serves(&world, "/covers/7-extra.png", response).await;

    let error = refusal(&world).await;

    assert!(error.contains("too large"), "{error}");
}

#[tokio::test]
async fn a_picture_over_the_limit_is_refused_when_its_length_is_not_named() {
    let world = World::new().await;
    let server = server_that_names_no_length();
    let mut show = media(SHOW.0);
    show["coverImage"]["large"] = json!(format!("http://{server}/cover.png"));
    world.answers(json!({ "Media": show })).await;
    world.catalog.refresh_show(SHOW).await.unwrap();
    // The one server this client may reach.
    let client = HttpClient::for_tests(&server.to_string()).unwrap();
    world.catalog.set_http(Some(client));

    let error = refusal(&world).await;

    assert!(error.contains("too large"), "{error}");
}

#[tokio::test]
async fn a_redirect_out_of_the_allowed_hosts_is_not_followed() {
    let world = knowing_the_show().await;
    let away = ResponseTemplate::new(302).insert_header("location", "https://example.com/a.png");
    serves(&world, "/covers/7-extra.png", away).await;

    let error = refusal(&world).await;

    assert!(
        error.contains("https://example.com is not on the list of allowed hosts"),
        "{error}"
    );
}

#[tokio::test]
async fn a_show_without_data_has_no_picture_and_nothing_is_asked() {
    let world = World::new().await;

    let result = world.catalog.image(route("cover/7/160")).await;

    assert!(matches!(result, Err(CatalogError::Image(_))));
    assert_eq!(downloads(&world).await, 0);
}

#[tokio::test]
async fn the_picture_used_longest_ago_goes_when_the_cache_is_full() {
    let world = knowing_the_show().await;
    serves(&world, "/covers/7-extra.png", picture()).await;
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

    world.catalog.image(route("cover/7/160")).await.unwrap();

    assert_eq!(world.database.image("banner:1").await.unwrap(), None);
    assert!(world.database.image("banner:2").await.unwrap().is_some());
    assert!(world.database.image("cover:7").await.unwrap().is_some());
    assert!(!folder.join("banner-1").exists());
    assert!(folder.join("banner-2").exists());
}

#[tokio::test]
async fn a_damaged_file_is_fetched_again_and_replaced() {
    let world = knowing_the_show().await;
    serves(&world, "/covers/7-extra.png", picture()).await;
    let asked = route("cover/7/160");
    world.catalog.image(asked).await.unwrap();
    let row = world.database.image("cover:7").await.unwrap().unwrap();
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
    serves(&world, "/covers/7-extra.png", picture()).await;
    world.catalog.image(route("cover/7/160")).await.unwrap();
    let left = world.folder.path().join("images").join("aa");
    std::fs::create_dir_all(&left).unwrap();
    std::fs::write(left.join("moonreel-Left01"), "half").unwrap();
    let stored = world.database.show(SHOW).await.unwrap().unwrap();
    let long_ago = unix_now() - 91 * 24 * 3600;
    let mut old = stored.data.clone();
    old.anilist_id = AnilistId(8);
    world.database.put_show(&old, long_ago).await.unwrap();

    world.catalog.tidy().await;

    assert_eq!(files(&world), 1);
    assert!(!left.join("moonreel-Left01").exists());
    assert!(world.database.show(SHOW).await.unwrap().is_some());
    assert_eq!(world.database.show(AnilistId(8)).await.unwrap(), None);
}

/// A server that sends its picture only when the test says so, which wiremock does not do.
fn server_that_waits() -> (
    SocketAddr,
    tokio::sync::oneshot::Receiver<()>,
    std::sync::mpsc::Sender<()>,
) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (arrived, arrival) = tokio::sync::oneshot::channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let asked = stream.read(&mut [0; 4096]).unwrap();
        assert!(asked > 0);
        let _ = arrived.send(());
        // Both fail only when the test is over.
        let _ = released.recv();
        let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n", PNG.len());
        let _ = stream
            .write_all(head.as_bytes())
            .and_then(|()| stream.write_all(PNG));
    });
    (address, arrival, release)
}

#[tokio::test]
async fn the_answer_about_a_flagged_show_does_not_wait_for_its_picture() {
    let world = World::new().await;
    let (pictures, arrived, release) = server_that_waits();
    let client = |server: SocketAddr| Some(HttpClient::for_tests(&server.to_string()).unwrap());
    // Known from before AniList flagged it.
    let mut old = stored_show(SHOW, "Old");
    old.cover_url = Some(format!("http://{pictures}/cover.png"));
    world.database.put_show(&old, 1).await.unwrap();
    let mut adult = media(SHOW.0);
    adult["isAdult"] = json!(true);
    world.answers(json!({ "Media": adult })).await;

    world.catalog.set_http(client(pictures));
    let download = world.catalog.image(route("cover/7/160"));
    let refresh = async {
        arrived.await.unwrap();
        // The download has its client already.
        world.catalog.set_http(client(*world.server.address()));
        let refreshed = world.catalog.refresh_show(SHOW).await;
        release.send(()).unwrap();
        refreshed
    };
    let (picture, refreshed) = tokio::join!(download, refresh);

    // It is, only if nobody waited for it: a download that is waited for runs out of time.
    assert_eq!(picture.unwrap().bytes, PNG);
    refreshed.unwrap();
    assert_eq!(world.database.show(SHOW).await.unwrap(), None);
    // It was kept after the show was gone, and goes all the same.
    let row = async || world.database.image("cover:7").await.unwrap();
    while row().await.is_some() || files(&world) > 0 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn cleared_pictures_are_asked_for_again() {
    let world = knowing_the_show().await;
    serves(&world, "/covers/7-extra.png", picture()).await;
    let asked = route("cover/7/160");
    world.catalog.image(asked).await.unwrap();

    world.catalog.clear_images().await.unwrap();

    assert_eq!(files(&world), 0);
    assert_eq!(world.database.image("cover:7").await.unwrap(), None);
    // The show stays.
    assert!(world.database.show(SHOW).await.unwrap().is_some());
    world.catalog.image(asked).await.unwrap();
    assert_eq!((downloads(&world).await, files(&world)), (2, 1));
}

#[tokio::test]
async fn clearing_what_was_fetched_keeps_the_shows_of_the_library() {
    let world = knowing_the_show().await;
    world.server.reset().await;
    world
        .answers(json!({
            "trending": { "media": [media(2)] },
            "season": { "media": [] }
        }))
        .await;
    refresh_lists(&world).await;
    world
        .database
        .set_library_status(SHOW, LibraryStatus::Watching, unix_now())
        .await
        .unwrap();

    world.catalog.clear_metadata().await.unwrap();

    assert!(world.database.show(SHOW).await.unwrap().is_some());
    assert_eq!(world.database.show(AnilistId(2)).await.unwrap(), None);
    let [trending, _] = lists(&world).await;
    assert!(trending.stale && trending.fetched_at.is_none());
}

#[tokio::test]
async fn a_part_of_the_episodes_does_not_stand_for_all_of_them() {
    let world = World::new().await;
    let of_the_show =
        json!({ "data": [{ "relationships": { "item": { "data": { "id": "9" } } } }] });
    let answer = ResponseTemplate::new(200).set_body_json(of_the_show);
    serves(&world, "/mappings", answer).await;
    let page = |offset: &str, body: Option<Value>| {
        let answer = match body {
            Some(body) => ResponseTemplate::new(200).set_body_json(body),
            None => ResponseTemplate::new(503),
        };
        Mock::given(path("/anime/9/episodes"))
            .and(query_param("page[offset]", offset))
            .respond_with(answer)
    };
    let of_an_episode = json!({ "attributes": { "number": 1, "canonicalTitle": "One" } });
    let first = json!({ "data": [of_an_episode], "links": { "next": "more" } });
    page("0", Some(first)).mount(&world.server).await;
    let gone = page("20", None).mount_as_scoped(&world.server).await;

    assert_eq!(world.catalog.episode_metadata(SHOW).await.unwrap(), []);

    // It is asked for again, and not in seven days.
    drop(gone);
    let last = json!({ "data": [] });
    page("20", Some(last)).mount(&world.server).await;
    let episodes = world.catalog.episode_metadata(SHOW).await.unwrap();
    assert_eq!(episodes[0].title.as_deref(), Some("One"));
}
