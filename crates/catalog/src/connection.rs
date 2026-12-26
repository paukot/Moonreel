// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::{Arc, PoisonError, RwLock};

use moonreel_common::http::HttpClient;

/// The HTTP client of the catalog, replaced when the proxy setting changes. Without one nothing
/// is asked: a proxy that cannot be used must not be gone around.
#[derive(Debug, Clone, Default)]
pub struct Connection(Arc<RwLock<Option<HttpClient>>>);

impl Connection {
    pub fn new(client: Option<HttpClient>) -> Self {
        Self(Arc::new(RwLock::new(client)))
    }

    pub fn set(&self, client: Option<HttpClient>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = client;
    }

    pub(crate) fn client(&self) -> Option<HttpClient> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
