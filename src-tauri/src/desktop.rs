// SPDX-License-Identifier: GPL-3.0-or-later

//! What the desktop does with a downloaded file: takes it into the trash, and shows it in the
//! file manager.

#[cfg(target_os = "linux")]
mod linux;

use std::path::Path;
#[cfg(unix)]
use std::time::Duration;

use moonreel_downloads::{Trash, TrashError};
#[cfg(unix)]
use moonreel_tools::launch::launch;
#[cfg(unix)]
use moonreel_tools::users_env::users_env;

/// A launcher that is still there after this long has taken what it was given.
#[cfg(unix)]
const LAUNCHER_GRACE: Duration = Duration::from_millis(250);

pub struct DesktopTrash;

#[async_trait::async_trait]
impl Trash for DesktopTrash {
    #[cfg(target_os = "linux")]
    async fn trash(&self, path: &Path) -> Result<(), TrashError> {
        let path = path.to_owned();
        let moved = tokio::task::spawn_blocking(move || linux::trash(&path)).await;
        moved.unwrap_or(Err(TrashError::Failed))
    }

    /// Not built yet for this system. The page offers to delete for good instead.
    #[cfg(not(target_os = "linux"))]
    async fn trash(&self, _: &Path) -> Result<(), TrashError> {
        Err(TrashError::Unavailable)
    }
}

/// Shows a file in the file manager, or where that cannot be asked opens the folder it is in.
pub async fn reveal(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        let file = path.to_owned();
        let shown = tokio::task::spawn_blocking(move || linux::show(&file)).await;
        if shown.unwrap_or(false) {
            return Ok(());
        }
    }
    open_with_the_system(path.parent().unwrap_or(path)).await
}

/// Opens the browser of the user, or the program for a folder. It is theirs: it gets their
/// environment, without what an AppImage adds, and it stays open after Moonreel.
#[cfg(unix)]
pub async fn open_with_the_system(what: impl AsRef<std::ffi::OsStr>) -> std::io::Result<()> {
    let env = users_env(std::env::vars_os());
    launch(open::commands(what), &env, LAUNCHER_GRACE).await
}

/// Windows has a call of its own for this, which waits for the shell.
#[cfg(windows)]
pub async fn open_with_the_system(what: impl AsRef<std::ffi::OsStr>) -> std::io::Result<()> {
    let what = what.as_ref().to_owned();
    tokio::task::spawn_blocking(move || open::that_detached(what))
        .await
        .map_err(std::io::Error::other)?
}

#[cfg(all(test, target_os = "linux"))]
#[path = "desktop_test.rs"]
mod desktop_test;
