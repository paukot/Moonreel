// SPDX-License-Identifier: GPL-3.0-or-later

//! The way to one service: every request waits its turn, and one that is refused as one too many
//! goes out again once the service allows it (docs/08-metadata-and-trackers.md, Rate limit).

use std::time::Duration;

use moonreel_common::http::{Connection, HttpClient, HttpError, RequestBuilder, Response};
use moonreel_common::limiter::{Limiter, Priority};
use tokio::time::Instant;

use crate::TrackerError;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Nobody looks at a button for longer.
const LONGEST_WAIT_OF_A_USER: Duration = Duration::from_secs(10);
/// How often one request is refused before it counts as failed.
const REFUSALS: u32 = 3;

#[derive(Debug, Clone)]
pub struct Line {
    connection: Connection,
    limiter: Limiter,
}

impl Line {
    /// The connection follows the proxy setting, and whoever else asks the same service shares
    /// the limiter.
    pub fn new(connection: Connection, limiter: Limiter) -> Self {
        Self {
            connection,
            limiter,
        }
    }

    /// Sends in the background, however long it has to wait.
    pub async fn send(
        &self,
        request: impl Fn(&HttpClient) -> Result<RequestBuilder, HttpError>,
    ) -> Result<Response, TrackerError> {
        self.send_by(request, Priority::Background, None).await
    }

    /// Sends what a user waits for. While the service has asked for a longer pause, it fails.
    pub async fn send_now(
        &self,
        request: impl Fn(&HttpClient) -> Result<RequestBuilder, HttpError>,
    ) -> Result<Response, TrackerError> {
        let deadline = Instant::now() + LONGEST_WAIT_OF_A_USER;
        self.send_by(request, Priority::Visible, Some(deadline))
            .await
    }

    async fn send_by(
        &self,
        request: impl Fn(&HttpClient) -> Result<RequestBuilder, HttpError>,
        priority: Priority,
        deadline: Option<Instant>,
    ) -> Result<Response, TrackerError> {
        let mut refused = 0;
        loop {
            let turn = self.limiter.acquire(priority, deadline).await;
            turn.map_err(|held| TrackerError::RateLimited {
                retry_after_s: Some(held.as_secs().max(1)),
            })?;
            let client = self
                .connection
                .client()
                .ok_or_else(|| TrackerError::Network("there is no connection to use".into()))?;
            let request = request(&client).map_err(|error| network(&error))?;
            let response = request
                .timeout(REQUEST_TIMEOUT)
                .send()
                .await
                .map_err(|error| network(&error.into()))?;
            let Some(wait) = self.limiter.heed(&response) else {
                return Ok(response);
            };
            tracing::warn!(seconds = wait.as_secs(), "a tracker asks to wait");
            refused += 1;
            if refused == REFUSALS {
                return Err(TrackerError::RateLimited {
                    retry_after_s: Some(wait.as_secs()),
                });
            }
        }
    }
}

fn network(error: &HttpError) -> TrackerError {
    TrackerError::Network(error.to_string())
}
