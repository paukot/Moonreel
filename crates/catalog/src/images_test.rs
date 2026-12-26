// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::AnilistId;
use moonreel_storage::Picture;

use super::{ImageRoute, sniff};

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
