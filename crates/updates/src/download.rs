// SPDX-License-Identifier: GPL-3.0-or-later

//! The one way a file named by the engine manifest gets on disk (docs/12-updates.md,
//! Verification).

use std::collections::BTreeSet;
use std::fs::File;
use std::io;
use std::path::Path;
use std::time::Duration;

use moonreel_common::http::{HttpClient, HttpError};
use sha2::{Digest, Sha256};
use tempfile::{NamedTempFile, TempPath};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;
use url::Url;

/// A file, by what it has to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// Tried in this order.
    pub urls: Vec<Url>,
    /// In lower-case hex.
    pub sha256: String,
    pub size: u64,
}

impl Wanted {
    /// For [`HttpClient::also_allowing`].
    pub fn hosts(&self) -> BTreeSet<String> {
        let names = self.urls.iter().filter_map(Url::host_str);
        names.map(Into::into).collect()
    }
}

/// Begins at 0 again with each address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub received: u64,
    pub total: u64,
}

/// A file whose size and checksum were right while it was written. It is deleted unless it is
/// put somewhere. Read it through [`Verified::file`]: another program could have changed what
/// lies under its name since.
#[derive(Debug)]
pub struct Verified {
    /// Open, and at its start.
    pub file: File,
    path: TempPath,
}

impl Verified {
    /// Gives it its name, in the folder it was downloaded to.
    pub fn keep_as(self, path: &Path) -> io::Result<()> {
        self.path.persist(path).map_err(io::Error::from)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("cancelled")]
    Cancelled,
    #[error("no address answered: {0}")]
    Unreachable(String),
    #[error("not the listed file: {0}")]
    WrongFile(String),
    #[error("could not write: {0}")]
    Disk(#[from] io::Error),
}

/// Downloads into a new file in `folder`. Nothing is ever read past the listed size. `longest`
/// is for each address; a server that stops sending is given up without it too.
pub async fn download(
    http: &HttpClient,
    wanted: &Wanted,
    folder: &Path,
    longest: Option<Duration>,
    progress: impl Fn(Progress) + Send + Sync,
    cancel: &CancellationToken,
) -> Result<Verified, DownloadError> {
    let mut worst = DownloadError::Unreachable("there is none".into());
    for url in &wanted.urls {
        let attempt = attempt(http, url, wanted, folder, &progress);
        let limited = async {
            match longest {
                None => attempt.await,
                Some(longest) => tokio::time::timeout(longest, attempt)
                    .await
                    .unwrap_or_else(|_| Err(DownloadError::Unreachable("took too long".into()))),
            }
        };
        let result = tokio::select! {
            biased;
            () = cancel.cancelled() => return Err(DownloadError::Cancelled),
            result = limited => result,
        };
        let host = url.host_str().unwrap_or_default();
        match result {
            Err(error @ (DownloadError::WrongFile(_) | DownloadError::Unreachable(_))) => {
                tracing::warn!(host, %error, "a download failed");
                // That something wrong was served says more than that nothing was.
                if !matches!(worst, DownloadError::WrongFile(_)) {
                    worst = error;
                }
            }
            done => return done,
        }
    }
    Err(worst)
}

async fn attempt(
    http: &HttpClient,
    url: &Url,
    wanted: &Wanted,
    folder: &Path,
    progress: &(impl Fn(Progress) + Send + Sync),
) -> Result<Verified, DownloadError> {
    let unreachable = |error: HttpError| DownloadError::Unreachable(error.to_string());
    let failed = |error| unreachable(HttpError::from(error));
    let total = wanted.size;
    progress(Progress { received: 0, total });

    let request = http.get(url.as_str()).map_err(unreachable)?;
    let mut response = request.send().await.map_err(failed)?;
    if !response.status().is_success() {
        let status = response.status().as_u16();
        return Err(DownloadError::Unreachable(format!("HTTP {status}")));
    }
    let too_large = || DownloadError::WrongFile(format!("more than {total} bytes"));
    if response.content_length().is_some_and(|size| size > total) {
        return Err(too_large());
    }

    let folder = folder.to_owned();
    let (file, path) = tokio::task::spawn_blocking(move || NamedTempFile::new_in(folder))
        .await
        .map_err(io::Error::other)??
        .into_parts();
    let mut file = tokio::fs::File::from_std(file);
    let mut hash = Sha256::new();
    let mut received = 0;
    while let Some(piece) = response.chunk().await.map_err(failed)? {
        received += piece.len() as u64;
        if received > total {
            return Err(too_large());
        }
        hash.update(&piece);
        file.write_all(&piece).await?;
        progress(Progress { received, total });
    }
    if received < total {
        return Err(DownloadError::WrongFile(format!(
            "{received} of {total} bytes"
        )));
    }
    if hex::encode(hash.finalize()) != wanted.sha256 {
        return Err(DownloadError::WrongFile("another checksum".into()));
    }
    file.flush().await?;
    file.rewind().await?;
    Ok(Verified {
        file: file.into_std().await,
        path,
    })
}
