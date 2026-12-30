// SPDX-License-Identifier: GPL-3.0-or-later

//! What is there. Nothing here asks the network.

use std::path::Path;

use moonreel_common::install_kind::InstallKind;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Setup;
use crate::discovery::{Found, Origin, Tool, ToolState};
use crate::distro::{self, Packages};

/// What the page lists, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum SetupTool {
    Mpv,
    Vlc,
    Syncplay,
    Ffmpeg,
}

impl SetupTool {
    pub const ALL: [Self; 4] = [Self::Mpv, Self::Vlc, Self::Syncplay, Self::Ffmpeg];

    /// As error codes name it.
    pub fn name(self) -> &'static str {
        self.tool().names()[0]
    }

    pub fn tool(self) -> Tool {
        match self {
            Self::Mpv => Tool::Mpv,
            Self::Vlc => Tool::Vlc,
            Self::Syncplay => Tool::Syncplay,
            Self::Ffmpeg => Tool::Ffmpeg,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SetupStatus {
    pub install_kind: InstallKind,
    /// Installs mpv and ffmpeg with the package manager of this system.
    pub command: Option<SystemCommand>,
    /// The root of this system is read-only, so its package manager is not the way in.
    pub image_based: bool,
    pub tools: Vec<ToolStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SystemCommand {
    /// "arch", "debian", "fedora" or "opensuse".
    pub family: String,
    pub command: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ToolPlace {
    Found,
    /// Only copies below the minimum. The version and the path are those of the first.
    TooOld,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ToolOrigin {
    /// Chosen by hand.
    User,
    System,
    /// mpv from a Flatpak. The path is that of `flatpak`.
    Flatpak,
    /// Carried inside the AppImage.
    Bundled,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ToolStatus {
    pub id: SetupTool,
    pub place: ToolPlace,
    /// None also for a tool that is there and names none.
    pub version: Option<String>,
    pub minimum: Option<String>,
    pub path: Option<String>,
    pub origin: Option<ToolOrigin>,
    /// The file chosen by hand, also when it does not work and another copy is in use.
    pub user_path: Option<String>,
}

impl Setup {
    /// `look_again`: also looks for what was known before.
    pub async fn status(&self, look_again: bool) -> SetupStatus {
        let discovery = &self.parts.discovery;
        if look_again {
            discovery.look_again().await;
        }
        let packages = distro::of_system(Path::new("/")).await;
        let mut tools = Vec::new();
        for id in SetupTool::ALL {
            tools.push(self.tool(id).await);
        }
        if look_again {
            self.changed.send_replace(());
        }
        SetupStatus {
            install_kind: self.parts.kind,
            command: packages.command().map(|install| SystemCommand {
                family: install.family.into(),
                command: install.command.into(),
            }),
            image_based: packages == Packages::Image,
            tools,
        }
    }

    async fn tool(&self, id: SetupTool) -> ToolStatus {
        let discovery = &self.parts.discovery;
        let (state, is_flatpak) = if id == SetupTool::Mpv {
            discovery.mpv((self.parts.wants_flatpak)(), false).await
        } else {
            (discovery.find(id.tool()).await, false)
        };
        let (place, found) = match state {
            ToolState::Found(found) => (ToolPlace::Found, Some(found)),
            ToolState::TooOld { found, .. } => (ToolPlace::TooOld, Some(found)),
            ToolState::Missing => (ToolPlace::Missing, None),
        };
        let origin = |found: &Found| match found.origin {
            _ if is_flatpak => ToolOrigin::Flatpak,
            Origin::User => ToolOrigin::User,
            Origin::System => ToolOrigin::System,
            Origin::Bundled => ToolOrigin::Bundled,
        };
        let shown = |path: &Path| path.display().to_string();
        ToolStatus {
            id,
            place,
            version: found
                .as_ref()
                .and_then(|found| Some(found.version?.to_string())),
            minimum: id.tool().minimum().map(|version| version.to_string()),
            path: found.as_ref().map(|found| shown(&found.path)),
            origin: found.as_ref().map(origin),
            user_path: discovery
                .user_path(id.tool())
                .await
                .map(|path| shown(&path)),
        }
    }
}
