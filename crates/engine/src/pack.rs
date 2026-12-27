// SPDX-License-Identifier: GPL-3.0-or-later

//! Engine packs: an untouched upstream script, the bridge written for it, and `pack.json`
//! (docs/04-engine-ani-cli.md, The engine pack).

use std::path::{Path, PathBuf};

use moonreel_common::pack::{BRIDGE, DESCRIPTION, SCRIPT};
pub use moonreel_common::pack::{ListedPack, ModeScope, PackInfo, PackList, PackOrigin, Verdict};
use serde::Deserialize;

use crate::error::EngineError;

/// The file the build fetches the bundled pack by.
const BUNDLED: &str = include_str!("../../../engine/manifest/bundled.json");

/// What may run. A pack's own `pack.json` never decides that, whatever origin it claims.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Trust {
    /// From the build-time list and from the signed one.
    pub packs: Vec<ListedPack>,
    /// The SHA-256 of each script the user accepted through the escape hatch
    /// (docs/12-updates.md, The escape hatch).
    pub accepted: Vec<String>,
}

/// `bundled.json`: the build-time list, which is the one pack inside this build.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Bundled {
    pub id: String,
    pub ani_cli_version: String,
    pub ani_cli_commit: String,
    pub provider: String,
    pub mode_scope: ModeScope,
    pub ani_cli: BundledScript,
    pub bridge: BundledBridge,
    /// As the signed list writes it. Which pack is newer is decided by it.
    pub released_at: String,
    pub min_app_version: String,
    pub selftest_title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BundledScript {
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BundledBridge {
    pub protocol: u32,
    pub sha256: String,
}

impl Bundled {
    pub fn read() -> Result<Self, EngineError> {
        serde_json::from_str(BUNDLED)
            .map_err(|error| EngineError::internal(&format!("bundled.json: {error}")))
    }

    /// The list of a pack that no list of this build names, from what its pack.json says.
    /// None unless that describes a bundled pack with a bridge. The files still have to
    /// pass against it, which says nothing about where they came from.
    pub fn describing(info: &PackInfo, selftest_title: String) -> Option<Self> {
        let list = Self {
            id: info.id.clone(),
            ani_cli_version: info.ani_cli_version.clone(),
            ani_cli_commit: info.ani_cli_commit.clone()?,
            provider: info.provider.clone(),
            mode_scope: info.mode_scope,
            ani_cli: BundledScript {
                sha256: info.ani_cli_sha256.clone(),
            },
            bridge: BundledBridge {
                protocol: info.bridge_protocol?,
                sha256: info.bridge_sha256.clone()?,
            },
            released_at: info.installed_at.clone(),
            min_app_version: info.min_app_version.clone()?,
            selftest_title,
        };
        list.is_described_by(info).then_some(list)
    }

    pub fn trusted(&self) -> ListedPack {
        ListedPack {
            id: self.id.clone(),
            ani_cli_sha256: self.ani_cli.sha256.clone(),
            bridge_sha256: Some(self.bridge.sha256.clone()),
            selftest_title: self.selftest_title.clone(),
        }
    }

    /// The `pack.json` of a copy that was installed at this time.
    pub fn info(&self, installed_at: String) -> PackInfo {
        PackInfo {
            id: self.id.clone(),
            ani_cli_version: self.ani_cli_version.clone(),
            ani_cli_commit: Some(self.ani_cli_commit.clone()),
            ani_cli_sha256: self.ani_cli.sha256.clone(),
            provider: self.provider.clone(),
            bridge_protocol: Some(self.bridge.protocol),
            bridge_sha256: Some(self.bridge.sha256.clone()),
            mode_scope: self.mode_scope,
            min_app_version: Some(self.min_app_version.clone()),
            origin: PackOrigin::Bundled,
            installed_at,
        }
    }

    /// Whether `info` says about this pack what the list says.
    pub fn is_described_by(&self, info: &PackInfo) -> bool {
        *info == self.info(info.installed_at.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack {
    pub info: PackInfo,
    folder: PathBuf,
}

impl Pack {
    /// Reads `pack.json`. The two scripts are checked by [`Pack::verify`], before every use.
    pub async fn load(folder: PathBuf) -> Result<Self, EngineError> {
        let name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        blocking(move || {
            let invalid = |reason: String| EngineError::PackInvalid { pack: name, reason };
            let text = match std::fs::read(folder.join(DESCRIPTION)) {
                Ok(text) => text,
                Err(error) => return Err(invalid(format!("{DESCRIPTION}: {error}"))),
            };
            match serde_json::from_slice(&text) {
                Ok(info) => Ok(Self { info, folder }),
                Err(error) => Err(invalid(format!("{DESCRIPTION}: {error}"))),
            }
        })
        .await
    }

    pub fn script(&self) -> PathBuf {
        self.folder.join(SCRIPT)
    }

    /// None for a pack that runs in fallback mode only.
    pub fn bridge(&self) -> Option<PathBuf> {
        self.info
            .bridge_sha256
            .as_ref()
            .map(|_| self.folder.join(BRIDGE))
    }

    /// Hashes both files again and compares them with `pack.json` and with what may run.
    pub async fn verify(&self, trust: &Trust) -> Result<(), EngineError> {
        if let Err(reason) = self.check_description(trust) {
            return Err(self.invalid(reason));
        }
        let (info, folder) = (self.info.clone(), self.folder.clone());
        blocking(move || Ok(info.check_files(&folder)))
            .await?
            .map_err(|reason| self.invalid(reason))
    }

    fn check_description(&self, trust: &Trust) -> Result<(), String> {
        let info = &self.info;
        if info.origin == PackOrigin::Untested {
            if info.bridge_sha256.is_some() {
                return Err("an untested pack with a bridge".into());
            }
            if !trust.accepted.contains(&info.ani_cli_sha256) {
                return Err("an untested pack that nobody accepted".into());
            }
            return Ok(());
        }
        let known = trust
            .packs
            .iter()
            .find(|known| known.id == info.id)
            .ok_or("not in the trusted list")?;
        if known.ani_cli_sha256 == info.ani_cli_sha256 && known.bridge_sha256 == info.bridge_sha256
        {
            Ok(())
        } else {
            Err(format!("{DESCRIPTION} differs from the trusted list"))
        }
    }

    pub(crate) fn copy_to(&self, folder: &Path) -> std::io::Result<()> {
        for name in [SCRIPT, BRIDGE, DESCRIPTION] {
            let from = self.folder.join(name);
            if name != BRIDGE || self.bridge().is_some() {
                // Read and written, not copied: a resource can be read-only.
                std::fs::write(folder.join(name), std::fs::read(from)?)?;
            }
        }
        Ok(())
    }

    fn invalid(&self, reason: String) -> EngineError {
        EngineError::PackInvalid {
            pack: self.info.id.clone(),
            reason,
        }
    }
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, EngineError> + Send + 'static,
) -> Result<T, EngineError> {
    match tokio::task::spawn_blocking(work).await {
        Ok(result) => result,
        Err(error) => Err(EngineError::Internal {
            detail: error.to_string(),
        }),
    }
}
