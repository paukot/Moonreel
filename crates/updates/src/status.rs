// SPDX-License-Identifier: GPL-3.0-or-later

//! What the page is told about the packs.

use moonreel_common::error::CommandError;
use moonreel_common::pack::{PackOrigin, Verdict};
use serde::Serialize;
use ts_rs::TS;

use crate::manifest::EntryState;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct EnginePacks {
    /// False when the active pack does not work: the health banner is due, or its last test
    /// failed and it has given no stream since.
    pub works: bool,
    /// The packs whose test runs now. What `test` says of them is only a stand-in.
    pub testing: Vec<String>,
    /// False in a build that trusts no signed list, and so asks for none.
    pub can_check: bool,
    /// Every installed pack, and the others that could be installed. Newest first.
    pub packs: Vec<EnginePack>,
    /// When the list was last asked for and an answer came.
    pub checked_at: Option<i64>,
    /// The last check of this run got a list, and that was less than an hour ago.
    pub checked_recently: bool,
    /// Why the last check of this run failed.
    pub check_error: Option<CommandError>,
    /// When the list in use was written.
    pub list_date: Option<i64>,
    /// The newest pack, unless it is in use: also one that is pinned away, did not pass its test
    /// or comes by itself.
    pub available: Option<PackOffer>,
    /// A newer pack that this version of the app cannot run.
    pub needs_app: Option<NeedsApp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct EnginePack {
    pub id: String,
    pub ani_cli_version: String,
    pub origin: PackOrigin,
    pub state: PackState,
    pub released_at: Option<i64>,
    pub installed: bool,
    pub active: bool,
    pub pinned: bool,
    pub test: Option<Verdict>,
    pub tested_at: Option<i64>,
    /// When it was last taken into use.
    pub activated_at: Option<i64>,
    pub removable: bool,
}

/// What the list says about a pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum PackState {
    Current,
    Superseded,
    Revoked,
    /// Nothing, or there is no list.
    Unlisted,
}

impl From<EntryState> for PackState {
    fn from(state: EntryState) -> Self {
        match state {
            EntryState::Current => Self::Current,
            EntryState::Superseded => Self::Superseded,
            EntryState::Revoked => Self::Revoked,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PackOffer {
    pub pack: String,
    /// Of ani-cli.
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct NeedsApp {
    pub pack: String,
    /// The Moonreel it needs.
    pub version: String,
}

/// What the newest ani-cli turned out to be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, rename = "UntestedScript")]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Fetched {
    /// The user has to say whether to use it.
    Unchecked {
        version: String,
        sha256: String,
        size: usize,
    },
    /// It is the script of an installed pack.
    Installed {
        pack: String,
        version: String,
        sha256: String,
        /// False for one that the user took unchecked before.
        is_checked: bool,
        active: bool,
    },
    /// It is the script of the newest pack of the signed list, which can be installed.
    Listed { pack: String, version: String },
}
