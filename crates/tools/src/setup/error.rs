// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;

use super::SetupTool;
use crate::version::Version;

/// docs/10-errors-and-recovery.md, Setup and tools.
#[derive(Debug, thiserror::Error)]
pub enum SetupError {
    #[error("the chosen file does not work as {0:?}")]
    PathInvalid(SetupTool),
    #[error("the chosen {0:?} is {1:?} and has to be {2} at least")]
    TooOld(SetupTool, Option<Version>, Version),
}

impl From<SetupError> for CommandError {
    fn from(error: SetupError) -> Self {
        let found = match &error {
            SetupError::PathInvalid(tool) => {
                Self::new("setup.path_invalid").with_param("tool", tool.name())
            }
            SetupError::TooOld(tool, found, needed) => Self::new("setup.version_too_old")
                .with_param("tool", tool.name())
                .with_param(
                    "found",
                    found.map(|found| found.to_string()).unwrap_or_default(),
                )
                .with_param("needed", needed.to_string()),
        };
        found.with_detail(error.to_string())
    }
}
