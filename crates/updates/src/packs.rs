// SPDX-License-Identifier: GPL-3.0-or-later

//! Signed packs on disk (docs/12-updates.md, Checking and installing).

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::Timestamp;
use moonreel_common::http::HttpClient;
use moonreel_common::names::is_folder_name;
use moonreel_common::pack::{BRIDGE, DESCRIPTION, PackInfo, PackOrigin, SCRIPT, STAGING_PREFIX};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

use crate::download::{DownloadError, Wanted, download};
use crate::error::UpdatesError;
use crate::manifest::PackEntry;

/// For each address of a file. A pack is about 40 KB.
const LONGEST: Duration = Duration::from_secs(60);

/// `<data>/engine/packs`.
#[derive(Debug, Clone)]
pub(crate) struct Packs(pub PathBuf);

impl Packs {
    /// Removes what an installation left that was cut off.
    pub async fn clear_staging(&self) -> io::Result<()> {
        self.clear(|name| name.starts_with(STAGING_PREFIX)).await
    }

    async fn clear(&self, is_over: impl Fn(&str) -> bool + Send + 'static) -> io::Result<()> {
        let folder = self.0.clone();
        blocking(move || {
            let entries = match std::fs::read_dir(folder) {
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
                entries => entries?,
            };
            for entry in entries {
                let entry = entry?;
                let name = entry.file_name();
                if is_over(&name.to_string_lossy()) && entry.file_type()?.is_dir() {
                    std::fs::remove_dir_all(entry.path())?;
                }
            }
            Ok(())
        })
        .await
    }

    /// Downloads a pack and puts it in its place, also over a damaged copy.
    pub async fn install(
        &self,
        http: &HttpClient,
        entry: &PackEntry,
    ) -> Result<PackInfo, UpdatesError> {
        let failed = |error: io::Error| UpdatesError::PackInstallFailed {
            pack: entry.id.clone(),
            detail: error.to_string(),
        };
        let packs = self.0.clone();
        let staged = blocking(move || {
            std::fs::create_dir_all(&packs)?;
            tempfile::Builder::new()
                .prefix(STAGING_PREFIX)
                .tempdir_in(packs)
        })
        .await
        .map_err(failed)?;

        let bridge = entry.bridge.as_ref().map(|bridge| (BRIDGE, &bridge.file));
        for (name, file) in std::iter::once((SCRIPT, &entry.script)).chain(bridge) {
            get(http, file, staged.path(), name)
                .await
                .map_err(|error| match error {
                    DownloadError::WrongFile(_) => {
                        UpdatesError::PackChecksumMismatch(entry.id.clone())
                    }
                    error => UpdatesError::PackInstallFailed {
                        pack: entry.id.clone(),
                        detail: format!("{name}: {error}"),
                    },
                })?;
        }

        let info = describe(entry);
        let (written, target) = (info.clone(), self.0.join(&entry.id));
        blocking(move || put_in_place(staged, &written, &target))
            .await
            .map_err(failed)?;
        Ok(info)
    }

    /// Whether the files of an installed pack are the listed ones.
    pub async fn is_intact(&self, entry: &PackEntry) -> bool {
        let bridge = entry.bridge.as_ref();
        let bridge = bridge.map(|bridge| bridge.file.sha256.clone());
        self.is(&entry.id, &entry.script.sha256, bridge).await
    }

    async fn is(&self, id: &str, script: &str, bridge: Option<String>) -> bool {
        let folder = self.0.join(id);
        let (id, script) = (id.to_owned(), script.to_owned());
        let check = blocking(move || {
            let text = std::fs::read(folder.join(DESCRIPTION))?;
            let info: PackInfo = serde_json::from_slice(&text)?;
            let is_the_same =
                info.id == id && info.ani_cli_sha256 == script && info.bridge_sha256 == bridge;
            Ok(is_the_same && info.check_files(&folder).is_ok())
        });
        check.await.unwrap_or(false)
    }

    /// Writes a pack that is only a script.
    pub async fn write(&self, info: &PackInfo, script: Vec<u8>) -> Result<(), UpdatesError> {
        let (packs, info, id) = (self.0.clone(), info.clone(), info.id.clone());
        blocking(move || {
            std::fs::create_dir_all(&packs)?;
            let staged = tempfile::Builder::new()
                .prefix(STAGING_PREFIX)
                .tempdir_in(&packs)?;
            std::fs::write(staged.path().join(SCRIPT), script)?;
            put_in_place(staged, &info, &packs.join(&info.id))
        })
        .await
        .map_err(|error| UpdatesError::PackInstallFailed {
            pack: id,
            detail: error.to_string(),
        })
    }

    /// Whether there is a pack of only this script.
    pub async fn has(&self, id: &str, sha256: &str) -> bool {
        self.is(id, sha256, None).await
    }

    /// Removes the folders with a name that begins like this and that `known` does not have.
    pub async fn clear_unknown(
        &self,
        beginning: &'static str,
        known: Vec<String>,
    ) -> io::Result<()> {
        self.clear(move |name| name.starts_with(beginning) && !known.iter().any(|id| id == name))
            .await
    }

    /// The ID can come from a database that something else has changed.
    pub async fn remove(&self, id: &str) -> io::Result<()> {
        if !is_folder_name(id) {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "the pack has a name that no folder of Moonreel has",
            ));
        }
        match tokio::fs::remove_dir_all(self.0.join(id)).await {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

async fn get(
    http: &HttpClient,
    file: &Wanted,
    folder: &Path,
    name: &str,
) -> Result<(), DownloadError> {
    // Nothing waits for it: whoever asks for a pack holds the lock on all of them.
    let cancel = CancellationToken::new();
    let verified = download(http, file, folder, Some(LONGEST), |_| {}, &cancel).await?;
    Ok(verified.keep_as(&folder.join(name))?)
}

/// `pack.json` comes from the signed entry, never from the network.
fn describe(entry: &PackEntry) -> PackInfo {
    PackInfo {
        id: entry.id.clone(),
        ani_cli_version: entry.ani_cli_version.clone(),
        ani_cli_commit: Some(entry.ani_cli_commit.clone()),
        ani_cli_sha256: entry.script.sha256.clone(),
        provider: entry.provider.clone(),
        bridge_protocol: entry.bridge.as_ref().map(|bridge| bridge.protocol),
        bridge_sha256: entry
            .bridge
            .as_ref()
            .map(|bridge| bridge.file.sha256.clone()),
        mode_scope: entry.mode_scope,
        min_app_version: entry.apps.min.map(|version| version.to_string()),
        origin: PackOrigin::Signed,
        installed_at: Timestamp::now().to_string(),
    }
}

/// Writes `pack.json` beside the files and moves the folder to its place.
fn put_in_place(staged: TempDir, info: &PackInfo, target: &Path) -> io::Result<()> {
    let text = serde_json::to_vec_pretty(info)?;
    std::fs::write(staged.path().join(DESCRIPTION), text)?;
    let check = |folder: &Path| info.check_files(folder).map_err(io::Error::other);
    // Between the download and here, and once more under the name it will run by.
    check(staged.path())?;
    replace(staged, target)?;
    check(target)
}

fn replace(staged: TempDir, target: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(target) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    std::fs::rename(staged.path(), target)?;
    // Its old place is empty now.
    let _ = staged.keep();
    Ok(())
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> io::Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(io::Error::other)?
}
