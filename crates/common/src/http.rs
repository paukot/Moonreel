// SPDX-License-Identifier: GPL-3.0-or-later

//! The only way Rust code in Moonreel makes a request. A clippy rule bans the HTTP library
//! everywhere else (docs/15-testing.md, Network allow-list).

#![expect(
    clippy::disallowed_types,
    reason = "this module is what the rule points to"
)]

use std::time::Duration;

pub use reqwest::{RequestBuilder, Response, StatusCode, header};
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
    #[error("no TLS provider is installed")]
    NoTlsProvider,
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

/// Makes ring the crypto provider of the process. `main` calls this before anything else:
/// building a client without a provider panics.
///
/// rustls marks its ring provider as deprecated because it has no post-quantum key exchange.
/// The updater plugin uses it all the same, so aws-lc would mean two crypto libraries
/// (docs/19-stack.md, reqwest).
#[expect(deprecated, reason = "the one provider shared with the updater plugin")]
pub fn install_tls_provider() {
    // Fails only when a provider is installed already, which is what is wanted.
    let _ = rustls::crypto::ring::default_provider().install_default();
}

#[derive(Debug, Clone, Default)]
struct AllowList {
    /// A mock server on this machine, as `host:port`, reached without TLS.
    test_server: Option<String>,
}

impl AllowList {
    fn check(&self, url: &Url) -> Result<(), String> {
        let host = url.host_str().unwrap_or_default();
        let listed = url.scheme() == "https"
            && url.port_or_known_default() == Some(443)
            && ALLOWED_HOSTS.contains(&host);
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

#[derive(Debug, Clone)]
pub struct HttpClient {
    client: reqwest::Client,
    allowed: AllowList,
}

impl HttpClient {
    /// `proxy` is the setting `network.proxy`. Empty means the proxy variables of the
    /// environment, if there are any.
    pub fn new(app_version: &str, proxy: &str) -> Result<Self, HttpError> {
        Self::build(app_version, proxy, AllowList::default())
    }

    /// A client that may also reach one local mock server, given as `host:port`.
    #[cfg(feature = "test-support")]
    pub fn for_tests(test_server: &str) -> Result<Self, HttpError> {
        install_tls_provider();
        let allowed = AllowList {
            test_server: Some(test_server.into()),
        };
        Self::build("test", "", allowed)
    }

    fn build(app_version: &str, proxy: &str, allowed: AllowList) -> Result<Self, HttpError> {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            return Err(HttpError::NoTlsProvider);
        }
        let on_redirect = allowed.clone();
        let mut builder = reqwest::Client::builder()
            .user_agent(format!("Moonreel/{app_version}"))
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .redirect(reqwest::redirect::Policy::custom(move |attempt| {
                if attempt.previous().len() > MAX_REDIRECTS {
                    return attempt.error("too many redirects");
                }
                match on_redirect.check(attempt.url()) {
                    Ok(()) => attempt.follow(),
                    Err(target) => attempt.error(RefusedRedirect(target)),
                }
            }));
        if !proxy.is_empty() {
            let proxy = reqwest::Proxy::all(proxy).map_err(|_| HttpError::InvalidProxy)?;
            builder = builder.proxy(proxy);
        }
        Ok(Self {
            client: builder.build()?,
            allowed,
        })
    }

    pub fn get(&self, url: &str) -> Result<RequestBuilder, HttpError> {
        Ok(self.client.get(self.checked(url)?))
    }

    pub fn post(&self, url: &str) -> Result<RequestBuilder, HttpError> {
        Ok(self.client.post(self.checked(url)?))
    }

    fn checked(&self, url: &str) -> Result<Url, HttpError> {
        let url = Url::parse(url).map_err(|_| HttpError::InvalidUrl)?;
        self.allowed.check(&url).map_err(HttpError::NotAllowed)?;
        Ok(url)
    }
}
