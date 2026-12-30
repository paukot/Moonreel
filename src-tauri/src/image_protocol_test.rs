// SPDX-License-Identifier: GPL-3.0-or-later

use tauri::http::Request;

use moonreel_catalog::{Image, ImageRoute};

use super::{anilist_asset_url, path, picture};

fn asked(address: &str) -> Option<ImageRoute> {
    let request = Request::get(address).body(Vec::new()).unwrap();
    ImageRoute::parse(&path(&request)?)
}

#[test]
fn either_way_of_writing_an_address_names_the_picture() {
    let expected = ImageRoute::parse("cover/7/160");
    assert!(expected.is_some());

    for address in [
        "moonreel-img://localhost/cover%2F7%2F160",
        "moonreel-img://localhost/cover/7/160",
    ] {
        assert_eq!(asked(address), expected, "{address}");
    }
}

#[test]
fn an_address_with_anything_else_is_refused() {
    for address in [
        "moonreel-img://localhost/",
        "moonreel-img://localhost/cover%2F7%2F160?url=a",
        "moonreel-img://localhost/cover%2F7%2F160%2F..",
        "moonreel-img://localhost/cover%252F7%252F160",
        "moonreel-img://localhost/%2Fetc%2Fpasswd",
        "moonreel-img://localhost/banner%2F..%2F..%2Fmoonreel.db",
    ] {
        assert_eq!(asked(address), None, "{address}");
    }
}

#[test]
fn only_a_plain_path_at_anilists_file_server_is_taken() {
    let address = |path| anilist_asset_url(path);
    assert_eq!(
        address("anilist-asset/file/character/1.jpg").as_deref(),
        Some("https://s4.anilist.co/file/character/1.jpg")
    );
    for refused in [
        "anilist-asset/",
        "anilist-asset//example.org/a.jpg",
        "anilist-asset/../a.jpg",
        "anilist-asset/a\\b.jpg",
        "asset/a.jpg",
    ] {
        assert_eq!(address(refused), None, "{refused}");
    }
}

/// What the web view needs to ask for an address once only (docs/appendix-b-open-spikes.md, S25).
#[test]
fn a_picture_may_be_kept_by_the_page() {
    let answer = picture(Image {
        bytes: vec![1, 2],
        mime: "image/jpeg",
    });

    let header = |name| answer.headers().get(name).unwrap().to_str().unwrap();
    assert_eq!(header("cache-control"), "max-age=31536000, immutable");
    assert_eq!(header("content-type"), "image/jpeg");
}
