// SPDX-License-Identifier: GPL-3.0-or-later

//! What a file has to be that is chosen by hand for a tool.

use std::env::consts::EXE_SUFFIX;
use std::path::Path;

use super::{Setup, SetupError, SetupTool};
use crate::discovery::{Tool, ToolState, is_same_program};

impl SetupTool {
    /// The programs of the system are always those of its `PATH`.
    pub fn can_be_chosen(self) -> bool {
        !matches!(self, Self::Sh | Self::Sed | Self::Grep | Self::Curl)
    }
}

impl Setup {
    /// Fails unless the file at `path` works as `tool`, and as everything `tool` is used for.
    pub async fn check_chosen(&self, tool: SetupTool, path: &Path) -> Result<(), SetupError> {
        let discovery = &self.parts.discovery;
        if !tool.can_be_chosen() {
            return Err(SetupError::PathInvalid(tool));
        }
        match discovery.judge(tool.tool(), path).await {
            ToolState::Found(_) => {}
            ToolState::TooOld { found, minimum } => {
                return Err(SetupError::TooOld(tool, found.version, minimum));
            }
            ToolState::Missing => return Err(SetupError::PathInvalid(tool)),
        }
        let is_usable = match tool {
            SetupTool::CurlImpersonate if !has_a_name_of_the_script(path) => false,
            SetupTool::CurlImpersonate => match discovery.first_on_path(path.parent()) {
                Some(first) if !is_same_program(&first, path) => {
                    return Err(SetupError::Outranked(tool, first));
                }
                // None for a folder that cannot be in a `PATH`.
                first => first.is_some(),
            },
            SetupTool::Ffmpeg => {
                let beside = path.with_file_name(format!("ffprobe{EXE_SUFFIX}"));
                discovery.accepts(Tool::Ffprobe, &beside).await
            }
            _ => true,
        };
        if is_usable {
            Ok(())
        } else {
            Err(SetupError::PathInvalid(tool))
        }
    }
}

/// ani-cli looks for a few names only.
fn has_a_name_of_the_script(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str());
    let name = name.and_then(|name| name.strip_suffix(EXE_SUFFIX));
    name.is_some_and(|name| Tool::CurlImpersonate.names().contains(&name))
}
