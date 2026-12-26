// SPDX-License-Identifier: GPL-3.0-or-later

//! Engine packs: an untouched upstream script, the bridge written for it, and `pack.json`
//! (docs/04-engine-ani-cli.md, The engine pack).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::EngineError;
use crate::types::ModeScope;

const SCRIPT: &str = "ani-cli";
const BRIDGE: &str = "moonreel-bridge.sh";
const DESCRIPTION: &str = "pack.json";

/// The file the build fetches the bundled pack by.
const BUNDLED: &str = include_str!("../../../engine/manifest/bundled.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackOrigin {
    /// Shipped inside the installer.
    Bundled,
    /// Downloaded from the signed manifest.
    Signed,
    /// Fetched by the user through the escape hatch. Never has a bridge.
    Untested,
}

/// `pack.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackInfo {
    pub id: String,
    pub ani_cli_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ani_cli_commit: Option<String>,
    pub ani_cli_sha256: String,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridge_protocol: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridge_sha256: Option<String>,
    #[serde(default)]
    pub mode_scope: ModeScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_app_version: Option<String>,
    pub origin: PackOrigin,
    pub installed_at: String,
}

/// The checksums a pack that is not untested has to have: from the build-time list or from
/// the signed manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedPack {
    pub id: String,
    pub ani_cli_sha256: String,
    pub bridge_sha256: Option<String>,
}

impl TrustedPack {
    /// The build-time list: the one pack inside this build.
    pub fn bundled() -> Result<Self, EngineError> {
        let bundled: Bundled =
            serde_json::from_str(BUNDLED).map_err(|error| EngineError::Internal {
                detail: format!("bundled.json: {error}"),
            })?;
        Ok(Self {
            id: bundled.id,
            ani_cli_sha256: bundled.ani_cli.sha256,
            bridge_sha256: Some(bundled.bridge.sha256),
        })
    }
}

/// The part of `bundled.json` that is needed at run time.
#[derive(Deserialize)]
struct Bundled {
    id: String,
    ani_cli: BundledFile,
    bridge: BundledFile,
}

#[derive(Deserialize)]
struct BundledFile {
    sha256: String,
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

    /// Hashes both files again and compares them with `pack.json` and, unless the pack is
    /// untested, with the trusted list.
    pub async fn verify(&self, trusted: &[TrustedPack]) -> Result<(), EngineError> {
        if let Err(reason) = self.check_description(trusted) {
            return Err(self.invalid(reason));
        }
        let mut files = vec![(self.script(), self.info.ani_cli_sha256.clone())];
        if let (Some(path), Some(sha256)) = (self.bridge(), self.info.bridge_sha256.clone()) {
            files.push((path, sha256));
        }
        blocking(move || {
            Ok(files
                .iter()
                .try_for_each(|(path, sha256)| check(path, sha256)))
        })
        .await?
        .map_err(|reason| self.invalid(reason))
    }

    fn check_description(&self, trusted: &[TrustedPack]) -> Result<(), String> {
        let info = &self.info;
        if info.origin == PackOrigin::Untested {
            return match info.bridge_sha256 {
                None => Ok(()),
                Some(_) => Err("an untested pack with a bridge".into()),
            };
        }
        let known = trusted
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

    fn invalid(&self, reason: String) -> EngineError {
        EngineError::PackInvalid {
            pack: self.info.id.clone(),
            reason,
        }
    }
}

fn check(path: &Path, sha256: &str) -> Result<(), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let bytes = std::fs::read(path).map_err(|error| format!("{name}: {error}"))?;
    if hex::encode(Sha256::digest(&bytes)) == sha256 {
        Ok(())
    } else {
        Err(format!("{name} has another checksum"))
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, EngineError> + Send + 'static,
) -> Result<T, EngineError> {
    match tokio::task::spawn_blocking(work).await {
        Ok(result) => result,
        Err(error) => Err(EngineError::Internal {
            detail: error.to_string(),
        }),
    }
}
