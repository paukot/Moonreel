// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;

use moonreel_common::http::{
    ALLOWED_HOSTS, ClientBuilder, HttpClient, HttpError, browser_link, outside_link,
};
use wiremock::matchers::{header, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[test]
fn the_list_is_the_table_in_the_documents() {
    let document = include_str!("../../../docs/13-legal-and-distribution.md");
    let (_, section) = document.split_once("### Network endpoints").unwrap();
    let (section, _) = section.split_once("\n## ").unwrap();

    let documented: BTreeSet<&str> = section
        .lines()
        .filter_map(|line| {
            let mut cells = line.split('|').skip(1).map(str::trim);
            let hosts = cells.next()?;
            (cells.next()? == "Moonreel").then_some(hosts)
        })
        .flat_map(|hosts| hosts.split('`').skip(1).step_by(2))
        .collect();

    assert_eq!(documented, ALLOWED_HOSTS.iter().copied().collect());
}

#[test]
fn only_listed_hosts_over_tls_are_accepted() {
    let client = HttpClient::new("1.2.3", "").unwrap();

    for host in ALLOWED_HOSTS {
        assert!(client.get(&format!("https://{host}/x")).is_ok(), "{host}");
    }
    for url in [
        "https://example.com/",
        "https://github.com.example.com/",
        "https://example.com/github.com",
        "https://github.com@example.com/",
        "https://gist.github.com/",
        "https://github.com:8443/",
        "http://github.com/",
        "http://127.0.0.1:8080/",
        "file:///etc/passwd",
    ] {
        assert!(
            matches!(client.get(url), Err(HttpError::NotAllowed(_))),
            "{url}"
        );
    }
    assert!(matches!(
        client.post("not a url"),
        Err(HttpError::InvalidUrl)
    ));
}

#[test]
fn a_bad_proxy_is_an_error() {
    assert!(HttpClient::new("1.2.3", "socks5://127.0.0.1:1080").is_ok());
    assert!(matches!(
        HttpClient::new("1.2.3", "http://"),
        Err(HttpError::InvalidProxy)
    ));
}

#[tokio::test]
async fn a_redirect_is_followed_only_to_an_allowed_host() {
    let server = MockServer::start().await;
    let redirect_to = |target: &str| ResponseTemplate::new(302).insert_header("location", target);
    Mock::given(path("/inside"))
        .respond_with(redirect_to("/end"))
        .mount(&server)
        .await;
    Mock::given(path("/outside"))
        .respond_with(redirect_to("https://example.com/end?token=1"))
        .mount(&server)
        .await;
    Mock::given(path("/end"))
        .and(header("user-agent", "Moonreel/test"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let client = HttpClient::for_tests(&server.address().to_string()).unwrap();

    let followed = client.get(&format!("{}/inside", server.uri())).unwrap();
    assert_eq!(followed.send().await.unwrap().status(), 200);

    let refused = client.get(&format!("{}/outside", server.uri())).unwrap();
    let error = HttpError::from(refused.send().await.unwrap_err());
    assert!(
        matches!(&error, HttpError::NotAllowed(target) if target == "https://example.com"),
        "{error}"
    );
}

/// A library that builds its own client gets the rules of ours.
#[expect(
    clippy::disallowed_types,
    reason = "the builder of a library is what the rules are for"
)]
#[tokio::test]
async fn a_client_built_elsewhere_follows_the_same_rules() {
    let server = MockServer::start().await;
    for (from, to) in [
        ("/inside", "/end"),
        ("/outside", "https://example.com/end"),
        ("/plain", "http://github.com/end"),
    ] {
        Mock::given(path(from))
            .respond_with(ResponseTemplate::new(302).insert_header("location", to))
            .mount(&server)
            .await;
    }
    Mock::given(path("/end"))
        .and(header("user-agent", "Moonreel/test"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    let ours = HttpClient::for_tests(&server.address().to_string()).unwrap();
    let theirs = ours
        .rules_for(ClientBuilder::new().user_agent("another"))
        .build()
        .unwrap();
    let get = |name: &str| theirs.get(format!("{}/{name}", server.uri())).send();

    assert_eq!(get("inside").await.unwrap().status(), 200);
    for (name, refused) in [
        ("outside", "https://example.com"),
        ("plain", "http://github.com"),
    ] {
        let error = HttpError::from(get(name).await.unwrap_err());
        assert!(
            matches!(&error, HttpError::NotAllowed(target) if target == refused),
            "{error}"
        );
    }

    assert!(ours.allows("https://github.com/x"));
    assert!(!ours.allows("http://github.com/x"));
    assert!(!ours.allows("https://example.com/x"));
    assert!(!ours.allows("no address"));
}

#[test]
fn the_hosts_of_a_list_are_added_for_one_client_only() {
    let client = HttpClient::new("1.2.3", "").unwrap();
    let names = |names: &[&str]| names.iter().map(|&name| name.into()).collect();
    let more = client
        .also_allowing(&names(&["tools.example.com"]))
        .unwrap();

    assert!(more.get("https://tools.example.com/x").is_ok());
    assert!(more.get("https://github.com/x").is_ok());
    for url in [
        "http://tools.example.com/x",
        "https://tools.example.com:8443/x",
        "https://sub.tools.example.com/x",
        "https://example.com/x",
    ] {
        assert!(more.get(url).is_err(), "{url}");
    }
    assert!(client.get("https://tools.example.com/x").is_err());

    for host in [
        "localhost",
        "a.localhost",
        "printer.local",
        "router",
        "example.com.",
        "127.0.0.1",
        "192.168.1.1",
        "0x7f.1",
        "[::1]",
        "user@example.com",
        "example.com/x",
        "",
    ] {
        let more = client.also_allowing(&names(&[host])).unwrap();
        assert!(more.get(&format!("https://{host}/x")).is_err(), "{host}");
    }
}

#[test]
fn a_client_for_one_server_reaches_nothing_else() {
    let client = HttpClient::only_for_tests("127.0.0.1:1234").unwrap();
    let hosts = BTreeSet::from(["tools.example.com".to_owned()]);
    for client in [client.also_allowing(&hosts).unwrap(), client] {
        assert!(client.get("http://127.0.0.1:1234/x").is_ok());
        for url in ["https://github.com/x", "https://tools.example.com/x"] {
            assert!(client.get(url).is_err(), "{url}");
        }
    }
}

#[tokio::test]
async fn a_redirect_to_a_host_the_list_does_not_name_is_refused() {
    let server = MockServer::start().await;
    Mock::given(path("/tool"))
        .respond_with(
            ResponseTemplate::new(302).insert_header("location", "https://other.example.com/"),
        )
        .mount(&server)
        .await;
    let client = HttpClient::for_tests(&server.address().to_string()).unwrap();
    let hosts = BTreeSet::from(["tools.example.com".to_owned()]);
    let client = client.also_allowing(&hosts).unwrap();

    let sent = client.get(&format!("{}/tool", server.uri())).unwrap();
    let error = HttpError::from(sent.send().await.unwrap_err());
    assert!(
        matches!(error, HttpError::NotAllowed(target) if target == "https://other.example.com")
    );
}

#[test]
fn the_browser_gets_pages_of_the_listed_sites_only() {
    let page = "https://anilist.co/anime/154587";
    assert_eq!(browser_link(page).as_deref(), Some(page));
    assert!(browser_link("https://myanimelist.net/anime/1").is_some());
    assert!(browser_link("https://github.com/paukot/Moonreel/releases").is_some());
    assert!(browser_link("https://github.com/mpv-player/mpv/commits/master").is_none());

    for refused in [
        "",
        "anilist.co",
        "http://anilist.co/anime/1",
        "https://anilist.co:8443/anime/1",
        "https://anilist.co.example.invalid/",
        "https://evil.example.invalid/?https://anilist.co",
        "https://anilist.co@example.invalid/",
        "https://user:pass@anilist.co/",
        "https://github.com/somebody/mpv/",
        "https://github.com/mpv-player/mpv-copy/",
        "https://github.com/paukot/Moonreel-copy/",
        "https://github.com/paukot/Moonreel-copy",
        "https://github.com/mpv-player/mpv-copy",
        "https://github.com/paukot",
        "https://github.com/mpv-player/mpv/../../somebody/mpv/",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "https://www.youtube.com/@somebody",
        "https://www.dailymotion.com/somebody",
    ] {
        assert_eq!(browser_link(refused), None, "{refused:?}");
    }
}

#[test]
fn a_link_of_a_show_is_a_page_of_the_open_web() {
    let page = "https://example.org/lantern?lang=en";
    assert_eq!(outside_link(page).as_deref(), Some(page));

    for refused in [
        "",
        "http://example.org/",
        "https://example.org:8443/",
        "https://user:pass@example.org/",
        "https://localhost/",
        "https://router.local/",
        "https://192.168.1.1/",
        "file:///etc/passwd",
        "javascript:alert(1)",
    ] {
        assert_eq!(outside_link(refused), None, "{refused:?}");
    }
}

/// Every address that a page passes: one that is refused is a button that only fails.
#[test]
fn the_browser_gets_every_address_that_a_page_passes() {
    let repository = env!("CARGO_PKG_REPOSITORY");
    for page in [
        // About: the source of a build that is not published, and of one that is.
        repository.to_owned(),
        format!("{repository}/tree/v1.0.0"),
        // About: all versions, and the page of a newer one.
        format!("{repository}/releases"),
        format!("{repository}/releases/tag/v1.0.0-beta.1"),
        // About: the two buttons for reports.
        format!("{repository}/issues/new/choose"),
        format!(
            "{repository}/blob/main/docs/13-legal-and-distribution.md#the-projects-public-face"
        ),
        // The show page.
        "https://anilist.co/anime/154587".to_owned(),
        "https://anilist.co/review/21".to_owned(),
        "https://www.youtube.com/watch?v=abc-DEF_1".to_owned(),
        "https://www.dailymotion.com/video/x7tgad0".to_owned(),
    ] {
        assert_eq!(browser_link(&page), Some(page.clone()), "{page}");
    }
}
