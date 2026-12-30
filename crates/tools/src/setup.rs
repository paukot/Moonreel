// SPDX-License-Identifier: GPL-3.0-or-later

//! Says which of the programs Moonreel uses are there, and checks one that is chosen by hand
//! (docs/11-platforms-and-packaging.md, Tools). Moonreel installs none itself (G73).

use std::sync::Arc;

use moonreel_common::install_kind::InstallKind;
use tokio::sync::watch;

use crate::discovery::Discovery;

mod chosen;
mod error;
mod status;

pub use error::SetupError;
pub use status::{SetupStatus, SetupTool, SystemCommand, ToolOrigin, ToolPlace, ToolStatus};

pub struct SetupParts {
    pub discovery: Arc<Discovery>,
    pub kind: InstallKind,
    /// Whether the settings ask for mpv from a Flatpak.
    pub wants_flatpak: Box<dyn Fn() -> bool + Send + Sync>,
}

pub struct Setup {
    parts: SetupParts,
    changed: watch::Sender<()>,
}

impl Setup {
    /// Looks for nothing yet.
    pub fn open(parts: SetupParts) -> Arc<Self> {
        Arc::new(Self {
            parts,
            changed: watch::Sender::new(()),
        })
    }

    /// Changes when every tool was looked for again: one of the system may have come or gone.
    pub fn changed(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }
}
