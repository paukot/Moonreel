// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Duration;

use moonreel_common::http::{HttpClient, HttpError};
use tokio_util::sync::CancellationToken;

#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    #[error("cancelled")]
    Cancelled,
    #[error("larger than {0} bytes")]
    TooLarge(u64),
    #[error("HTTP 404")]
    NotFound,
    #[error("{0}")]
    Unreachable(String),
}

impl From<HttpError> for FetchError {
    fn from(error: HttpError) -> Self {
        Self::Unreachable(error.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    pub bytes: Vec<u8>,
    /// Where it came from in the end, after every redirect.
    pub final_url: String,
}

/// Gets a small file into memory: at most `largest` bytes, in `longest` in all.
pub async fn fetch_bounded(
    http: &HttpClient,
    url: &str,
    largest: u64,
    longest: Duration,
    cancel: &CancellationToken,
) -> Result<Fetched, FetchError> {
    let work = async {
        let mut response = http.get(url)?.send().await.map_err(HttpError::from)?;
        match response.status().as_u16() {
            200..300 => {}
            404 => return Err(FetchError::NotFound),
            status => return Err(FetchError::Unreachable(format!("HTTP {status}"))),
        }
        if response.content_length().is_some_and(|size| size > largest) {
            return Err(FetchError::TooLarge(largest));
        }
        let final_url = response.url().to_string();
        let mut bytes = Vec::new();
        while let Some(piece) = response.chunk().await.map_err(HttpError::from)? {
            if (bytes.len() + piece.len()) as u64 > largest {
                return Err(FetchError::TooLarge(largest));
            }
            bytes.extend_from_slice(&piece);
        }
        Ok(Fetched { bytes, final_url })
    };
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(FetchError::Cancelled),
        result = tokio::time::timeout(longest, work) => {
            result.unwrap_or_else(|_| Err(FetchError::Unreachable("took too long".into())))
        }
    }
}
