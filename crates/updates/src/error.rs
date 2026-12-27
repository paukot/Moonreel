// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_storage::StorageError;

/// docs/10-errors-and-recovery.md, Updates.
#[derive(Debug, thiserror::Error)]
pub enum UpdatesError {
    #[error("no place gave the engine manifest: {0}")]
    ManifestUnreachable(String),
    #[error("the engine manifest is not signed by a key this build trusts")]
    SignatureInvalid,
    #[error("the engine manifest is older than the one in use")]
    ManifestRollback,
    #[error("the engine manifest cannot be read by this version: {0}")]
    ManifestUnsupported(String),
    #[error("a file of {0} is not the one in the engine manifest")]
    PackChecksumMismatch(String),
    #[error("{pack} needs Moonreel {version}")]
    PackNeedsNewerApp { pack: String, version: String },
    #[error("{pack} could not be installed: {detail}")]
    PackInstallFailed { pack: String, detail: String },
    #[error("{0} is not a pack that can be used")]
    PackUnknown(String),
    #[error("{0} is not the newest pack")]
    PackNotNewest(String),
    #[error("{0} has to stay")]
    PackInUse(String),
    #[error("the newest ani-cli could not be fetched: {0}")]
    UntestedFetchFailed(String),
    #[error("what was fetched is not taken for ani-cli: {0}")]
    UntestedRejected(String),
    #[error("the newest ani-cli has been withdrawn")]
    UntestedWithdrawn,
    #[error("the fetched script is not here any more")]
    UntestedExpired,
    #[error("could not look for a newer version of the app: {0}")]
    AppCheckFailed(String),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

impl UpdatesError {
    pub(crate) fn to_command(&self) -> CommandError {
        let new = CommandError::new;
        let found = match self {
            Self::ManifestUnreachable(_) => new("updates.manifest_unreachable").retryable(),
            Self::SignatureInvalid => new("updates.signature_invalid"),
            Self::ManifestRollback => new("updates.manifest_rollback"),
            Self::ManifestUnsupported(_) => new("updates.manifest_unsupported"),
            Self::PackChecksumMismatch(pack) => new("updates.pack_checksum_mismatch")
                .with_param("pack", pack)
                .retryable(),
            Self::PackNeedsNewerApp { pack, version } => new("updates.pack_needs_newer_app")
                .with_param("pack", pack)
                .with_param("version", version),
            Self::PackInstallFailed { pack, .. } => new("updates.pack_install_failed")
                .with_param("pack", pack)
                .retryable(),
            Self::PackUnknown(pack) => new("updates.pack_unknown").with_param("pack", pack),
            Self::PackNotNewest(pack) => new("updates.pack_not_newest").with_param("pack", pack),
            Self::PackInUse(pack) => new("updates.pack_in_use").with_param("pack", pack),
            Self::UntestedFetchFailed(_) => new("updates.untested_fetch_failed").retryable(),
            Self::UntestedRejected(_) => new("updates.untested_rejected"),
            Self::UntestedWithdrawn => new("updates.untested_withdrawn"),
            Self::UntestedExpired => new("updates.untested_expired"),
            Self::AppCheckFailed(_) => new("updates.app_check_failed").retryable(),
            Self::Storage(_) => new("storage.io").retryable(),
        };
        found.with_detail(self.to_string())
    }
}

impl From<UpdatesError> for CommandError {
    fn from(error: UpdatesError) -> Self {
        match error {
            UpdatesError::Storage(error) => error.into(),
            error => error.to_command(),
        }
    }
}
