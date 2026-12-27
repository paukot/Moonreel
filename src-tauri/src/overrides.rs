// SPDX-License-Identifier: GPL-3.0-or-later
//! What an `e2e` build takes from the environment (docs/15-testing.md, End-to-end). Read
//! here and nowhere else.

use std::ffi::OsString;
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overrides {
    /// Holds everything the app would otherwise keep in the user's folders.
    pub data: Option<PathBuf>,
    /// The folder of a made-up engine pack, as `scripts/e2e-pack.mjs` writes it.
    pub pack: Option<PathBuf>,
    /// A mock AniList on this machine, as `127.0.0.1:port`.
    pub anilist: Option<SocketAddr>,
    /// Where programs are looked for in the place of `PATH`, so that a test run finds no
    /// player of the machine.
    pub search_path: Option<OsString>,
}

#[cfg(feature = "e2e")]
pub fn read(var: impl Fn(&str) -> Option<OsString>) -> Overrides {
    let folder = |name| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    Overrides {
        data: folder("MOONREEL_E2E_DATA_DIR"),
        pack: folder("MOONREEL_E2E_PACK"),
        // Only this machine: the variable must not send the app anywhere else.
        anilist: var("MOONREEL_E2E_ANILIST")
            .and_then(|value| value.to_str()?.parse::<SocketAddr>().ok())
            .filter(|address| address.ip().is_loopback()),
        search_path: var("MOONREEL_E2E_SEARCH_PATH").filter(|value| !value.is_empty()),
    }
}

/// A build without the feature has no overrides, whatever the environment says.
#[cfg(not(feature = "e2e"))]
pub fn read(_var: impl Fn(&str) -> Option<OsString>) -> Overrides {
    Overrides::default()
}

#[cfg(test)]
#[path = "overrides_test.rs"]
mod overrides_test;
