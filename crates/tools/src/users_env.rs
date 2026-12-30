// SPDX-License-Identifier: GPL-3.0-or-later

//! The environment for the user's own programs, such as a player: what Moonreel was started
//! with, without what an AppImage adds for itself (docs/03-architecture.md, Process and
//! threading model).

use std::env::{join_paths, split_paths};
use std::ffi::{OsStr, OsString};
use std::path::Path;

/// Set about the image, not by the user: by the AppImage runtime, `PYTHONDONTWRITEBYTECODE` by the
/// image's starter, and `GTK_THEME` by its GTK hook, which writes it over the user's own.
const OF_THE_IMAGE: [&str; 6] = [
    "APPDIR",
    "APPIMAGE",
    "ARGV0",
    "OWD",
    "GTK_THEME",
    "PYTHONDONTWRITEBYTECODE",
];

/// Has the garbage collector of the page's process work as on a computer with 512 MB of memory. It
/// goes by all there is, and on a large one lets hundreds of megabytes pile up. WebKit has no
/// function for it, and one that does not know the variable leaves it alone.
pub const PAGE_HEAP: (&str, &str) = ("JSC_forceRAMSize", "536870912");

/// A program of the system must not load the libraries and plugins of the image, so every
/// path into it goes. A variable that held nothing else goes as well, and so does what is meant for
/// Moonreel's own page: a browser may be of WebKit too.
pub fn users_env(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
) -> Vec<(OsString, OsString)> {
    let of_the_page =
        |(name, value): &(OsString, OsString)| name == PAGE_HEAP.0 && value == PAGE_HEAP.1;
    let vars: Vec<_> = vars.into_iter().filter(|var| !of_the_page(var)).collect();
    let image = vars
        .iter()
        .find(|(name, value)| name == "APPDIR" && !value.is_empty())
        .map(|(_, value)| value.clone());
    let Some(image) = image else {
        return vars;
    };
    vars.into_iter()
        .filter(|(name, _)| !OF_THE_IMAGE.iter().any(|one| name == one))
        .filter_map(|(name, value)| {
            let value = without(&name, &value, Path::new(&image))?;
            Some((name, value))
        })
        .collect()
}

fn without(name: &OsStr, value: &OsStr, image: &Path) -> Option<OsString> {
    let paths: Vec<_> = split_paths(value).collect();
    if !paths.iter().any(|path| path.starts_with(image)) {
        return Some(value.to_owned());
    }
    // The GTK hook also puts `/usr/share` into `XDG_DATA_DIRS`, between the image's folder and
    // what was there. Left in, it would hide that nothing was, and go before what was.
    let of_the_hook = (name == "XDG_DATA_DIRS")
        .then(|| {
            paths
                .windows(2)
                .position(|pair| pair[0].starts_with(image) && pair[1] == Path::new("/usr/share"))
        })
        .flatten()
        .map(|before| before + 1);
    let kept = paths
        .iter()
        .enumerate()
        .filter(|(at, path)| {
            Some(*at) != of_the_hook && !path.starts_with(image) && !path.as_os_str().is_empty()
        })
        .map(|(_, path)| path);
    join_paths(kept).ok().filter(|kept| !kept.is_empty())
}
