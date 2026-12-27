// SPDX-License-Identifier: GPL-3.0-or-later

//! How this copy of Moonreel was installed (docs/11-platforms-and-packaging.md, Install kinds).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

/// Lies beside the program of the portable build.
const PORTABLE_MARK: &str = "moonreel.portable";
/// Written beside the program by the Windows installer.
const UNINSTALLER: &str = "uninstall.exe";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum InstallKind {
    Appimage,
    Nsis,
    Portable,
    Dmg,
    /// A package of the system, or built from source.
    System,
}

/// What the kind is read from.
#[derive(Debug, Clone, Copy)]
pub struct Installation<'a> {
    /// As `std::env::consts::OS` names it.
    pub os: &'a str,
    /// The running program, with links resolved.
    pub program: &'a Path,
    /// `APPIMAGE` and `APPDIR`.
    pub image: Option<&'a OsStr>,
    pub image_folder: Option<&'a OsStr>,
}

impl InstallKind {
    /// Of the running program.
    pub fn of_this_program() -> Self {
        with_this_program(Self::of).unwrap_or(Self::System)
    }

    pub fn of(installation: &Installation) -> Self {
        let Installation { os, program, .. } = installation;
        let beside = |name: &str| program.with_file_name(name).is_file();
        match *os {
            "linux" if installation.runs_from_its_image() => Self::Appimage,
            "windows" if beside(PORTABLE_MARK) => Self::Portable,
            "windows" if beside(UNINSTALLER) => Self::Nsis,
            "macos" if is_in_a_bundle(program) => Self::Dmg,
            _ => Self::System,
        }
    }
}

/// The AppImage that the running program is in, by the name its runtime gives it. None where
/// `APPIMAGE` is only inherited.
pub fn own_image() -> Option<PathBuf> {
    with_this_program(|program| program.own_image().map(Path::to_owned))?
}

fn with_this_program<T>(look: impl FnOnce(&Installation) -> T) -> Option<T> {
    let program = std::env::current_exe().and_then(|program| program.canonicalize());
    Some(look(&Installation {
        os: std::env::consts::OS,
        program: &program.ok()?,
        image: std::env::var_os("APPIMAGE").as_deref(),
        image_folder: std::env::var_os("APPDIR").as_deref(),
    }))
}

impl Installation<'_> {
    pub fn own_image(&self) -> Option<&Path> {
        (InstallKind::of(self) == InstallKind::Appimage)
            .then_some(self.image)?
            .map(Path::new)
    }

    /// Whatever another AppImage starts inherits the variables of that image, so they count only
    /// when the program lies in the image they name.
    fn runs_from_its_image(&self) -> bool {
        let (Some(image), Some(folder)) = (self.image, self.image_folder) else {
            return false;
        };
        if image.is_empty() || folder.is_empty() {
            return false;
        }
        Path::new(folder)
            .canonicalize()
            .is_ok_and(|folder| self.program.starts_with(folder))
    }
}

fn is_in_a_bundle(program: &Path) -> bool {
    let mut folders = program.ancestors().skip(1);
    let mut next_is = |name: &str| {
        folders
            .next()
            .and_then(Path::file_name)
            .is_some_and(|folder| folder == name)
    };
    next_is("MacOS")
        && next_is("Contents")
        && folders
            .next()
            .and_then(Path::extension)
            .is_some_and(|extension| extension == "app")
}
