// SPDX-License-Identifier: GPL-3.0-or-later

//! What a file has to be that is chosen by hand for a tool.

use std::path::Path;

use super::{Setup, SetupError, SetupTool};
use crate::discovery::ToolState;

impl SetupTool {
    /// ffmpeg is always the one of `PATH`.
    pub fn can_be_chosen(self) -> bool {
        self != Self::Ffmpeg
    }
}

impl Setup {
    /// Fails unless the file at `path` works as `tool`.
    pub async fn check_chosen(&self, tool: SetupTool, path: &Path) -> Result<(), SetupError> {
        if !tool.can_be_chosen() {
            return Err(SetupError::PathInvalid(tool));
        }
        match self.parts.discovery.judge(tool.tool(), path).await {
            ToolState::Found(_) => Ok(()),
            ToolState::TooOld { found, minimum } => {
                Err(SetupError::TooOld(tool, found.version, minimum))
            }
            ToolState::Missing => Err(SetupError::PathInvalid(tool)),
        }
    }
}
