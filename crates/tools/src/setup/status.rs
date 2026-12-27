// SPDX-License-Identifier: GPL-3.0-or-later

//! What is there and what could be installed. Nothing here asks the network.

use std::path::Path;

use moonreel_common::error::CommandError;
use moonreel_common::install_kind::InstallKind;
use moonreel_updates::{Archive, Manifest, ToolEntry};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Setup, SetupProgress, lock};
use crate::discovery::{Found, Origin, Tool, ToolState};
use crate::distro::{self, Packages};
use crate::managed::ManagedTool;

/// What the page lists, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum SetupTool {
    Sh,
    Sed,
    Grep,
    Curl,
    Mpv,
    Vlc,
    Syncplay,
    YtDlp,
    Ffmpeg,
    CurlImpersonate,
}

impl SetupTool {
    pub const ALL: [Self; 10] = [
        Self::Sh,
        Self::Sed,
        Self::Grep,
        Self::Curl,
        Self::Mpv,
        Self::Vlc,
        Self::Syncplay,
        Self::YtDlp,
        Self::Ffmpeg,
        Self::CurlImpersonate,
    ];

    /// As error codes name it.
    pub fn name(self) -> &'static str {
        match ManagedTool::with(self.tool()) {
            Some(tool) => tool.name(),
            None => self.tool().names()[0],
        }
    }

    pub fn tool(self) -> Tool {
        match self {
            Self::Sh => Tool::Sh,
            Self::Sed => Tool::Sed,
            Self::Grep => Tool::Grep,
            Self::Curl => Tool::Curl,
            Self::Mpv => Tool::Mpv,
            Self::Vlc => Tool::Vlc,
            Self::Syncplay => Tool::Syncplay,
            Self::YtDlp => Tool::YtDlp,
            Self::Ffmpeg => Tool::Ffmpeg,
            Self::CurlImpersonate => Tool::CurlImpersonate,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SetupStatus {
    pub install_kind: InstallKind,
    pub list: ToolList,
    /// Installs mpv, yt-dlp and ffmpeg with the package manager of this system.
    pub command: Option<SystemCommand>,
    /// The root of this system is read-only, so its package manager is not the way in.
    pub image_based: bool,
    /// mpv can also come from a Flatpak here.
    pub takes_flatpak: bool,
    pub tools: Vec<ToolStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SystemCommand {
    /// "arch", "debian", "fedora" or "opensuse".
    pub family: String,
    pub command: String,
}

/// The signed list that says what can be downloaded.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ToolList {
    Ready,
    /// The first attempt of this run is not over.
    Loading,
    Unavailable {
        error: CommandError,
    },
    /// This build has no key to check a list with, and never asks for one.
    Untrusted,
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
    /// Installed by Moonreel.
    Managed,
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
    /// Moonreel's own copy, also when another one is in use.
    pub managed: Option<ManagedCopy>,
    pub download: Option<ToolDownload>,
    /// Why there is no `download`. Always there without one.
    pub no_download: Option<NoDownload>,
    /// `download` is another version than Moonreel's own copy.
    pub update: bool,
    /// The installation that runs.
    pub installing: Option<SetupProgress>,
    /// How the last installation of this run failed.
    pub failed: Option<CommandError>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ManagedCopy {
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ToolDownload {
    pub version: String,
    /// What is downloaded, in bytes.
    #[ts(type = "number")]
    pub size: u64,
    /// What it takes on the disk, in bytes.
    #[ts(type = "number")]
    pub disk: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum NoDownload {
    /// Moonreel never offers this tool.
    NotOffered,
    /// mpv on Linux: the package manager has it.
    PackageManager,
    /// This build was made without downloads of tools.
    Disabled,
    /// This build has no key to check the list with.
    Untrusted,
    /// The list could not be fetched yet.
    NoList,
    /// The list has none for this system.
    NotListed,
}

impl Setup {
    /// `look_again`: also looks for what was known before.
    pub async fn status(&self, look_again: bool) -> SetupStatus {
        let discovery = &self.parts.discovery;
        if look_again {
            discovery.look_again().await;
        }
        let packages = distro::of_system(Path::new("/")).await;
        let list = self.list();
        let mut tools = Vec::new();
        for id in SetupTool::ALL {
            tools.push(self.tool(id).await);
        }
        if look_again {
            self.changed.send_replace(());
        }
        SetupStatus {
            install_kind: self.parts.kind,
            list,
            command: packages.command().map(|install| SystemCommand {
                family: install.family.into(),
                command: install.command.into(),
            }),
            image_based: packages == Packages::Image,
            takes_flatpak: cfg!(target_os = "linux"),
            tools,
        }
    }

    fn list(&self) -> ToolList {
        if !self.parts.updates.trusts_a_list() {
            return ToolList::Untrusted;
        }
        let list = self.parts.updates.list();
        let state = list.borrow();
        match (&state.list, &state.last) {
            (Some(_), _) => ToolList::Ready,
            (None, Some(Err(error))) => ToolList::Unavailable {
                error: error.clone(),
            },
            (None, _) => ToolList::Loading,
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
            Origin::Managed => ToolOrigin::Managed,
            Origin::Bundled => ToolOrigin::Bundled,
        };
        let own = ManagedTool::with(id.tool());
        let copy = match own {
            Some(tool) => {
                let store = self.parts.store.clone();
                let read = tokio::task::spawn_blocking(move || store.installed(tool));
                read.await.ok().flatten()
            }
            None => None,
        };
        let listed = self.listed(id, own);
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
            update: match (&copy, &listed) {
                (Some(copy), Ok(entry)) => copy.record.sha256 != entry.file.sha256,
                _ => false,
            },
            managed: copy.map(|copy| ManagedCopy {
                version: copy.record.version,
            }),
            no_download: listed.as_ref().err().copied(),
            download: listed.ok().map(|entry| ToolDownload {
                version: entry.version,
                size: entry.file.size,
                disk: entry.unpacked_size,
            }),
            installing: own.and_then(|tool| {
                let runs = lock(&self.runs);
                Some(runs.get(&tool)?.latest.borrow().clone())
            }),
            failed: own.and_then(|tool| lock(&self.failed).get(&tool).cloned()),
        }
    }

    fn listed(&self, id: SetupTool, own: Option<ManagedTool>) -> Result<ToolEntry, NoDownload> {
        let Some(tool) = own else {
            let is_packaged = id == SetupTool::Mpv && cfg!(target_os = "linux");
            return Err(if is_packaged {
                NoDownload::PackageManager
            } else {
                NoDownload::NotOffered
            });
        };
        if !cfg!(feature = "managed") {
            return Err(NoDownload::Disabled);
        }
        if !self.parts.updates.trusts_a_list() {
            return Err(NoDownload::Untrusted);
        }
        let list = self.parts.updates.list();
        let list = list.borrow().list.clone().ok_or(NoDownload::NoList)?;
        listed(&list.manifest, tool)
            .cloned()
            .ok_or(NoDownload::NotListed)
    }
}

/// The entry for this system, if this version can unpack it.
pub(super) fn listed(list: &Manifest, tool: ManagedTool) -> Option<&ToolEntry> {
    list.tool(tool.name(), std::env::consts::OS, std::env::consts::ARCH)
        .filter(|entry| entry.archive != Archive::SevenZ)
}
