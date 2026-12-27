// SPDX-License-Identifier: GPL-3.0-or-later
//! What a build for testing takes from the environment (docs/15-testing.md, End-to-end). Read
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
    /// A server on this machine in the place of the one with the signed list, as
    /// `127.0.0.1:port`, and the public key of the throwaway pair that signs its list.
    pub manifest: Option<SocketAddr>,
    pub manifest_key: Option<String>,
    /// The same for the newer versions of the app. The key is in the form of `tauri signer`.
    pub update: Option<SocketAddr>,
    pub update_key: Option<String>,
    /// The file a newer version takes the place of, and that is started then.
    pub appimage: Option<PathBuf>,
    /// Where programs are looked for in the place of `PATH`, so that a test run finds no
    /// player of the machine.
    pub search_path: Option<OsString>,
    /// Every pack runs in fallback mode. Also in a debug build.
    pub force_fallback: bool,
}

#[cfg(any(debug_assertions, feature = "e2e"))]
fn force_fallback(var: impl Fn(&str) -> Option<OsString>) -> bool {
    var("MOONREEL_FORCE_FALLBACK").is_some_and(|value| value == "1")
}

#[cfg(feature = "e2e")]
pub fn read(var: impl Fn(&str) -> Option<OsString>) -> Overrides {
    let path = |name| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    // Only this machine: the variable must not send the app anywhere else.
    let server = |name| {
        var(name)
            .and_then(|value| value.to_str()?.parse::<SocketAddr>().ok())
            .filter(|address| address.ip().is_loopback())
    };
    let text = |name| {
        var(name)
            .and_then(|value| value.into_string().ok())
            .filter(|value| !value.is_empty())
    };
    Overrides {
        data: path("MOONREEL_E2E_DATA_DIR"),
        pack: path("MOONREEL_E2E_PACK"),
        anilist: server("MOONREEL_E2E_ANILIST"),
        manifest: server("MOONREEL_E2E_MANIFEST"),
        manifest_key: text("MOONREEL_E2E_MANIFEST_KEY"),
        update: server("MOONREEL_E2E_UPDATE"),
        update_key: text("MOONREEL_E2E_UPDATE_KEY"),
        appimage: path("MOONREEL_E2E_APPIMAGE"),
        search_path: var("MOONREEL_E2E_SEARCH_PATH").filter(|value| !value.is_empty()),
        force_fallback: force_fallback(&var),
    }
}

/// A debug build can only be told to run in fallback mode.
#[cfg(all(debug_assertions, not(feature = "e2e")))]
pub fn read(var: impl Fn(&str) -> Option<OsString>) -> Overrides {
    Overrides {
        force_fallback: force_fallback(var),
        ..Overrides::default()
    }
}

/// Any other build has no overrides, whatever the environment says.
#[cfg(not(any(debug_assertions, feature = "e2e")))]
pub fn read(_var: impl Fn(&str) -> Option<OsString>) -> Overrides {
    Overrides::default()
}

#[cfg(test)]
#[path = "overrides_test.rs"]
mod overrides_test;
