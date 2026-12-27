// SPDX-License-Identifier: GPL-3.0-or-later

//! Starting Moonreel again after its end (docs/03-architecture.md, Process and threading model).

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use moonreel_common::install_kind::own_image;
use moonreel_tools::users_env::users_env;

use crate::overrides::Overrides;

/// The file this Moonreel was started from. None where the system does not say it.
#[derive(Debug, Clone)]
pub struct ThisProgram(Option<PathBuf>);

impl ThisProgram {
    pub fn read(overrides: &Overrides) -> Self {
        let given = overrides.data.as_ref().and(overrides.appimage.clone());
        let own = || own_image().or_else(|| std::env::current_exe().ok());
        Self(given.or_else(own))
    }

    /// Whether the file is still there and may be run. It is asked before anything is done that
    /// ends the app: at the end there is nothing left that could say that it did not start.
    pub fn can_start(&self) -> bool {
        self.0.as_deref().is_some_and(may_be_run)
    }

    /// `vars` is the environment of this process, `home` the folder it starts in: the one this
    /// process is in may be in an image that goes with it.
    pub fn start(
        &self,
        vars: impl IntoIterator<Item = (OsString, OsString)>,
        home: Option<&Path>,
    ) -> io::Result<()> {
        let Some(mut command) = self.command(vars, home) else {
            return Err(io::ErrorKind::NotFound.into());
        };
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // What ends this process from a terminal must not end the new one.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command.spawn().map(drop)
    }

    fn command(
        &self,
        vars: impl IntoIterator<Item = (OsString, OsString)>,
        home: Option<&Path>,
    ) -> Option<Command> {
        let mut command = Command::new(self.0.as_ref()?);
        command.env_clear().envs(users_env(vars));
        if let Some(home) = home.filter(|folder| folder.is_dir()) {
            command.current_dir(home);
        }
        Some(command)
    }
}

fn may_be_run(file: &Path) -> bool {
    std::fs::metadata(file).is_ok_and(|found| {
        #[cfg(unix)]
        let may_be_run = std::os::unix::fs::PermissionsExt::mode(&found.permissions()) & 0o111 != 0;
        #[cfg(not(unix))]
        let may_be_run = true;
        found.is_file() && may_be_run
    })
}

#[cfg(all(test, unix))]
#[path = "restart_test.rs"]
mod restart_test;
