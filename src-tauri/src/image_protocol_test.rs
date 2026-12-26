// SPDX-License-Identifier: GPL-3.0-or-later

use tauri::http::Request;

use moonreel_catalog::ImageRoute;

use super::route;

fn asked(address: &str) -> Option<ImageRoute> {
    route(&Request::get(address).body(Vec::new()).unwrap())
}

#[test]
fn the_address_of_either_system_names_the_same_picture() {
    let expected = ImageRoute::parse("cover/7/large");
    assert!(expected.is_some());

    for address in [
        "moonreel-img://localhost/cover%2F7%2Flarge",
        "http://moonreel-img.localhost/cover%2F7%2Flarge",
        "moonreel-img://localhost/cover/7/large",
    ] {
        assert_eq!(asked(address), expected, "{address}");
    }
}

#[test]
fn an_address_with_anything_else_is_refused() {
    for address in [
        "moonreel-img://localhost/",
        "moonreel-img://localhost/cover%2F7%2Flarge?url=a",
        "moonreel-img://localhost/cover%2F7%2Flarge%2F..",
        "moonreel-img://localhost/cover%252F7%252Flarge",
        "moonreel-img://localhost/%2Fetc%2Fpasswd",
        "moonreel-img://localhost/banner%2F..%2F..%2Fmoonreel.db",
    ] {
        assert_eq!(asked(address), None, "{address}");
    }
}
