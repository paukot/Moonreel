// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::{CommandError, ErrorParam};
use moonreel_storage::StorageError;

/// One variant per code of docs/10-errors-and-recovery.md, catalog.
#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error("AniList could not be reached: {0}")]
    Network(String),
    #[error("AniList asks to wait {seconds} s")]
    RateLimited { seconds: u64 },
    #[error("AniList does not have this show")]
    NotFound,
    #[error("AniList sent something unexpected: {0}")]
    BadResponse(String),
    #[error("the picture could not be loaded: {0}")]
    Image(String),
    #[error("the search result is not known any more")]
    ResultGone,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

impl From<CatalogError> for CommandError {
    fn from(error: CatalogError) -> Self {
        let detail = error.to_string();
        let command_error = match error {
            CatalogError::Network(_) => Self::new("catalog.network").retryable(),
            CatalogError::RateLimited { seconds } => {
                let mut error = Self::new("catalog.rate_limited").retryable();
                // A wait is at most an hour, far inside what a number holds exactly.
                #[expect(clippy::cast_precision_loss)]
                let seconds = ErrorParam::Number(seconds as f64);
                error.params.insert("seconds".into(), seconds);
                error
            }
            CatalogError::NotFound => Self::new("catalog.not_found"),
            CatalogError::BadResponse(_) => Self::new("catalog.bad_response").retryable(),
            CatalogError::Image(_) => Self::new("catalog.image_failed").retryable(),
            CatalogError::ResultGone => Self::new("engine.result_shifted"),
            CatalogError::Storage(error) => return error.into(),
        };
        command_error.with_detail(detail)
    }
}
