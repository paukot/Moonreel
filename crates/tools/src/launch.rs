// SPDX-License-Identifier: GPL-3.0-or-later

//! Handing something on to a program of the user's, such as their browser.

use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Starts the first of the launchers that takes it, with `env` and nothing else, in the home
/// folder that `env` names, and leaves it running: a program of the user's stays open after
/// Moonreel. One that has not ended after `grace` has taken it.
pub async fn launch(
    launchers: Vec<Command>,
    env: &[(OsString, OsString)],
    grace: Duration,
) -> io::Result<()> {
    let mut failed = io::Error::new(io::ErrorKind::NotFound, "no program to open it with");
    // Not the folder Moonreel is in, which for an AppImage is inside the image. The image can
    // stay mounted all the same while such a program runs: it inherits the descriptors by which
    // the AppImage runtime sees that the app is still there.
    let home = env
        .iter()
        .find(|(name, _)| name == "HOME")
        .map(|(_, value)| Path::new(value))
        .filter(|folder| folder.is_dir());
    for mut launcher in launchers {
        launcher
            .env_clear()
            .envs(env.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(home) = home {
            launcher.current_dir(home);
        }
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut launcher, 0);
        let args: Vec<_> = launcher.get_args().collect();
        tracing::info!(program = ?launcher.get_program(), "starting a program");
        // They may hold a title.
        tracing::debug!(?args, "what it is given");

        let mut child = match tokio::process::Command::from(launcher).spawn() {
            Ok(child) => child,
            Err(error) => {
                failed = error;
                continue;
            }
        };
        match tokio::time::timeout(grace, child.wait()).await {
            Err(_) => return Ok(()),
            Ok(Ok(status)) if status.success() => return Ok(()),
            Ok(Ok(status)) => failed = io::Error::other(status.to_string()),
            Ok(Err(error)) => failed = error,
        }
    }
    Err(failed)
}
