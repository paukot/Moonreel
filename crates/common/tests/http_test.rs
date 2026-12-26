// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;

use moonreel_common::http::{ALLOWED_HOSTS, HttpClient, HttpError, install_tls_provider};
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
    install_tls_provider();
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
    install_tls_provider();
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
