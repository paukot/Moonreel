// SPDX-License-Identifier: GPL-3.0-or-later

//! What an engine pack is on disk (docs/04-engine-ani-cli.md, The engine pack), and what the
//! signed list says about packs. `updates` writes packs and `engine` runs them, and neither
//! knows the other.

use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

/// The files of a pack's folder.
pub const SCRIPT: &str = "ani-cli";
pub const BRIDGE: &str = "moonreel-bridge.sh";
pub const DESCRIPTION: &str = "pack.json";

/// A pack that is not complete yet lies beside the others in a folder of this name.
pub const STAGING_PREFIX: &str = ".new-";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum PackOrigin {
    /// Shipped inside the installer.
    Bundled,
    /// Downloaded from the signed manifest.
    Signed,
    /// Fetched by the user through the escape hatch. Never has a bridge.
    Untested,
}

impl PackOrigin {
    /// As `engine_packs.origin` holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Bundled => "bundled",
            Self::Signed => "signed",
            Self::Untested => "untested",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        [Self::Bundled, Self::Signed, Self::Untested]
            .into_iter()
            .find(|origin| origin.name() == name)
    }
}

/// Where sub or dub makes a difference for a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ModeScope {
    /// Only when resolving.
    Links,
    /// In searches and episode lists too. Always correct, at the cost of extra requests.
    #[default]
    All,
}

impl ModeScope {
    /// As `engine_packs.mode_scope` holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Links => "links",
            Self::All => "all",
        }
    }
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

impl PackInfo {
    /// Hashes the scripts in `folder` and compares them with this description. Blocks.
    pub fn check_files(&self, folder: &Path) -> Result<(), String> {
        check(&folder.join(SCRIPT), &self.ani_cli_sha256)?;
        match &self.bridge_sha256 {
            Some(sha256) => check(&folder.join(BRIDGE), sha256),
            None => Ok(()),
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

/// A pack the signed list lets this version of the app run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedPack {
    pub id: String,
    pub ani_cli_sha256: String,
    /// None for a pack that runs in fallback mode only.
    pub bridge_sha256: Option<String>,
    /// What its self-test searches for.
    pub selftest_title: String,
}

/// What the signed list says about packs. Empty without a list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PackList {
    pub packs: Vec<ListedPack>,
    /// The IDs of withdrawn packs. The bundled one can be among them.
    pub revoked: Vec<String>,
    /// The SHA-256 of each withdrawn script that no pack of the list still uses.
    pub revoked_scripts: Vec<String>,
}

/// What a pack's test at the source says about the pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Passed,
    /// The source answered, and the pack could not use the answer.
    Failed,
    /// It could not be tried, for a reason that is not the pack's: no connection, a missing
    /// program, no answer in time.
    Unclear,
}

impl Verdict {
    /// As `engine_packs.test_result` holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Unclear => "unclear",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        [Self::Passed, Self::Failed, Self::Unclear]
            .into_iter()
            .find(|verdict| verdict.name() == name)
    }
}
