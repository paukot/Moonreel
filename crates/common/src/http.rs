// SPDX-License-Identifier: GPL-3.0-or-later

//! The only way Rust code in Moonreel makes a request. A clippy rule bans the HTTP library
//! everywhere else (docs/15-testing.md, Network allow-list).

#![expect(
    clippy::disallowed_types,
    reason = "this module is what the rule points to"
)]

use std::collections::BTreeSet;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

pub use reqwest::{ClientBuilder, RequestBuilder, Response, StatusCode, header};
use url::Url;

/// Every host Moonreel itself may contact, as listed in docs/13-legal-and-distribution.md,
/// Network endpoints. A test compares the two.
pub const ALLOWED_HOSTS: &[&str] = &[
    "graphql.anilist.co",
    "s4.anilist.co",
    "api.aniskip.com",
    "myanimelist.net",
    "api.myanimelist.net",
    "kitsu.app",
    "github.com",
    "raw.githubusercontent.com",
    "codeload.github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// The sites Moonreel sends the user's browser to (docs/13, Network endpoints).
pub(crate) const BROWSER_HOSTS: &[&str] = &[
    "anilist.co",
    "github.com",
    "myanimelist.net",
    "www.dailymotion.com",
    "www.youtube.com",
];

/// Anybody can have a page on GitHub, so only these repositories' own pages and what lies below
/// them are opened there.
const GITHUB_PAGES: &[&str] = &["/paukot/Moonreel/"];

/// Of the sites for videos, the page of one video only: a trailer.
fn is_video(url: &Url) -> bool {
    match url.host_str() {
        Some("www.youtube.com") => url.path() == "/watch",
        Some("www.dailymotion.com") => url.path().starts_with("/video/"),
        _ => true,
    }
}

const MAX_REDIRECTS: usize = 10;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Between two reads, not for the whole request: a tool download may take minutes.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("not a valid address")]
    InvalidUrl,
    #[error("{0} is not on the list of allowed hosts")]
    NotAllowed(String),
    #[error("the proxy address is not valid")]
    InvalidProxy,
    #[error("the request timed out")]
    Timeout,
    #[error("the request failed: {0}")]
    Request(#[source] reqwest::Error),
}

impl From<reqwest::Error> for HttpError {
    fn from(error: reqwest::Error) -> Self {
        let mut source = std::error::Error::source(&error);
        while let Some(inner) = source {
            if let Some(refused) = inner.downcast_ref::<RefusedRedirect>() {
                return Self::NotAllowed(refused.0.clone());
            }
            source = inner.source();
        }
        if error.is_timeout() {
            Self::Timeout
        } else {
            // The address may carry a search text or a token.
            Self::Request(error.without_url())
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("redirected to {0}, which is not on the list of allowed hosts")]
struct RefusedRedirect(String);

#[derive(Debug, Clone, Default)]
struct AllowList {
    /// Besides the fixed list, see [`HttpClient::also_allowing`].
    more: BTreeSet<String>,
    /// A mock server on this machine, as `host:port`, reached without TLS.
    test_server: Option<String>,
    /// Then nothing else is reached, whatever a list names.
    is_closed: bool,
}

impl AllowList {
    fn check(&self, url: &Url) -> Result<(), String> {
        let host = url.host_str().unwrap_or_default();
        let listed = !self.is_closed
            && url.scheme() == "https"
            && url.port_or_known_default() == Some(443)
            && (ALLOWED_HOSTS.contains(&host) || self.more.contains(host));
        let is_test_server = self
            .test_server
            .as_deref()
            .is_some_and(|server| server == url.authority());
        if listed || is_test_server {
            Ok(())
        } else {
            Err(format!("{}://{}", url.scheme(), host))
        }
    }
}

/// The link as it is handed to the user's browser. None for anything but a page of one of
/// those sites over TLS.
pub fn browser_link(link: &str) -> Option<String> {
    let url = Url::parse(link).ok()?;
    let listed = url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && url
            .host_str()
            .is_some_and(|host| BROWSER_HOSTS.contains(&host));
    let is_below =
        |page: &str| url.path().starts_with(page) || page.strip_suffix('/') == Some(url.path());
    let is_known =
        url.host_str() != Some("github.com") || GITHUB_PAGES.iter().any(|page| is_below(page));
    let listed = listed && is_known && is_video(&url);
    listed.then(|| url.into())
}

/// An address that AniList gives for a show, as it is handed to the user's browser: a page of
/// the open web over TLS, and never one of this machine or its network.
pub fn outside_link(link: &str) -> Option<String> {
    let url = Url::parse(link).ok()?;
    let is_page = url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(is_public_name);
    is_page.then(|| url.into())
}

/// A DNS name that is not one of this machine or its network, as a URL holds it.
fn is_public_name(host: &str) -> bool {
    let as_url = Url::parse(&format!("https://{host}/"));
    let is_name = as_url
        .is_ok_and(|url| url.domain() == Some(host) && url.as_str() == format!("https://{host}/"));
    let last = host.rsplit('.').next().unwrap_or_default();
    is_name && host.contains('.') && !["", "localhost", "local", "internal"].contains(&last)
}

#[derive(Debug, Clone)]
pub struct HttpClient {
    client: reqwest::Client,
    allowed: AllowList,
    app_version: String,
    proxy: Option<reqwest::Proxy>,
}

impl HttpClient {
    /// `proxy` is the setting `network.proxy`. Empty means the proxy variables of the
    /// environment, if there are any.
    pub fn new(app_version: &str, proxy: &str) -> Result<Self, HttpError> {
        let proxy = match proxy {
            "" => None,
            proxy => Some(reqwest::Proxy::all(proxy).map_err(|_| HttpError::InvalidProxy)?),
        };
        Self::build(app_version, proxy, AllowList::default())
    }

    /// A client that may also reach one local mock server, given as `host:port`.
    #[cfg(feature = "test-support")]
    pub fn for_tests(test_server: &str) -> Result<Self, HttpError> {
        let allowed = AllowList {
            test_server: Some(test_server.into()),
            ..AllowList::default()
        };
        Self::build("test", None, allowed)
    }

    /// A client that reaches this server and nothing else, not even the hosts of a list. For the
    /// app under test, whose list may name the real place of a file.
    #[cfg(feature = "test-support")]
    pub fn only_for_tests(test_server: &str) -> Result<Self, HttpError> {
        let allowed = AllowList {
            test_server: Some(test_server.into()),
            is_closed: true,
            ..AllowList::default()
        };
        Self::build("test", None, allowed)
    }

    fn build(
        app_version: &str,
        proxy: Option<reqwest::Proxy>,
        allowed: AllowList,
    ) -> Result<Self, HttpError> {
        let client = follow_rules(
            reqwest::Client::builder(),
            app_version,
            proxy.as_ref(),
            &allowed,
        );
        Ok(Self {
            client: client.build()?,
            allowed,
            app_version: app_version.into(),
            proxy,
        })
    }

    /// The rules of this client for one that a library builds itself: its redirects, time
    /// limits, proxy and name. The first address of a request is not among them, see
    /// [`Self::allows`].
    pub fn rules_for(&self, builder: ClientBuilder) -> ClientBuilder {
        follow_rules(
            builder,
            &self.app_version,
            self.proxy.as_ref(),
            &self.allowed,
        )
    }

    /// Whether this client would ask this address.
    pub fn allows(&self, url: &str) -> bool {
        self.checked(url).is_ok()
    }

    /// This client, which may also reach `hosts`. For the hosts a verified list names, and for
    /// one download: the client is dropped with it, and no other request gets the hosts. They
    /// follow the rules of the fixed ones, redirects included. An address of this machine or
    /// its network is refused as before.
    pub fn also_allowing(&self, hosts: &BTreeSet<String>) -> Result<Self, HttpError> {
        let public = hosts.iter().filter(|host| is_public_name(host));
        let allowed = AllowList {
            more: public.cloned().collect(),
            ..self.allowed.clone()
        };
        Self::build(&self.app_version, self.proxy.clone(), allowed)
    }

    pub fn get(&self, url: &str) -> Result<RequestBuilder, HttpError> {
        Ok(self.client.get(self.checked(url)?))
    }

    pub fn post(&self, url: &str) -> Result<RequestBuilder, HttpError> {
        Ok(self.client.post(self.checked(url)?))
    }

    pub fn put(&self, url: &str) -> Result<RequestBuilder, HttpError> {
        Ok(self.client.put(self.checked(url)?))
    }

    pub fn delete(&self, url: &str) -> Result<RequestBuilder, HttpError> {
        Ok(self.client.delete(self.checked(url)?))
    }

    fn checked(&self, url: &str) -> Result<Url, HttpError> {
        let url = Url::parse(url).map_err(|_| HttpError::InvalidUrl)?;
        self.allowed.check(&url).map_err(HttpError::NotAllowed)?;
        Ok(url)
    }
}

fn follow_rules(
    builder: ClientBuilder,
    app_version: &str,
    proxy: Option<&reqwest::Proxy>,
    allowed: &AllowList,
) -> ClientBuilder {
    let allowed = allowed.clone();
    let builder = builder
        .user_agent(format!("Moonreel/{app_version}"))
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .redirect(reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() > MAX_REDIRECTS {
                return attempt.error("too many redirects");
            }
            match allowed.check(attempt.url()) {
                Ok(()) => attempt.follow(),
                Err(target) => attempt.error(RefusedRedirect(target)),
            }
        }));
    match proxy {
        Some(proxy) => builder.proxy(proxy.clone()),
        None => builder,
    }
}

/// The client of a module, replaced when the proxy setting changes. Without one nothing is
/// asked: a proxy that cannot be used must not be gone around.
#[derive(Debug, Clone, Default)]
pub struct Connection(Arc<RwLock<Option<HttpClient>>>);

impl Connection {
    pub fn new(client: Option<HttpClient>) -> Self {
        Self(Arc::new(RwLock::new(client)))
    }

    pub fn set(&self, client: Option<HttpClient>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = client;
    }

    pub fn client(&self) -> Option<HttpClient> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
