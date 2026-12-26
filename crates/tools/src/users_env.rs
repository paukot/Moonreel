// SPDX-License-Identifier: GPL-3.0-or-later

//! The environment for the user's own programs, such as a player: what Moonreel was started
//! with, without what an AppImage adds for itself (docs/03-architecture.md, Process and
//! threading model).

use std::env::{join_paths, split_paths};
use std::ffi::{OsStr, OsString};
use std::path::Path;

/// Set about the image, not by the user: by the AppImage runtime, and `GTK_THEME` by the image's
/// GTK hook, which writes it over the user's own.
const OF_THE_IMAGE: [&str; 5] = ["APPDIR", "APPIMAGE", "ARGV0", "OWD", "GTK_THEME"];

/// A program of the system must not load the libraries and plugins of the image, so every
/// path into it goes. A variable that held nothing else goes as well.
pub fn users_env(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, OsString)> {
    let vars: Vec<_> = vars.into_iter().collect();
    let image = vars
        .iter()
        .find(|(name, value)| name == "APPDIR" && !value.is_empty())
        .map(|(_, value)| value.clone());
    let Some(image) = image else {
        return vars;
    };
    vars.into_iter()
        .filter(|(name, _)| !OF_THE_IMAGE.iter().any(|one| name == one))
        .filter_map(|(name, value)| Some((name, without(&value, Path::new(&image))?)))
        .collect()
}

fn without(value: &OsStr, image: &Path) -> Option<OsString> {
    if !split_paths(value).any(|path| path.starts_with(image)) {
        return Some(value.to_owned());
    }
    let kept: Vec<_> = split_paths(value)
        .filter(|path| !path.starts_with(image) && !path.as_os_str().is_empty())
        .collect();
    join_paths(kept).ok().filter(|kept| !kept.is_empty())
}
