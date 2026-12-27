// SPDX-License-Identifier: GPL-3.0-or-later

//! Putting a new AppImage in the place of the one that runs (docs/12-updates.md, The app).

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

use moonreel_common::error::CommandError;
use moonreel_common::install_kind::own_image;
use moonreel_storage::{make_beside, put_in_place, remove_beside};

/// Why a new version was not installed. The old one is in its place in every case.
#[derive(Debug, thiserror::Error)]
pub enum AppInstallError {
    #[error("the new version could not be fetched: {0}")]
    Download(String),
    #[error("the new version is not what the project has signed: {0}")]
    Signature(String),
    #[error("{} may not be replaced: {detail}", path.display())]
    NotWritable { path: PathBuf, detail: String },
    #[error("{} is not the file that runs", .0.display())]
    Replaced(PathBuf),
    #[error("the new version could not be written: {0}")]
    Disk(String),
}

impl From<AppInstallError> for CommandError {
    fn from(error: AppInstallError) -> Self {
        let (reason, path) = match &error {
            AppInstallError::Download(_) => ("download", None),
            AppInstallError::Signature(_) => ("signature", None),
            AppInstallError::NotWritable { path, .. } => ("not_writable", Some(path)),
            AppInstallError::Replaced(path) => ("replaced", Some(path)),
            AppInstallError::Disk(_) => ("disk", None),
        };
        let mut told = Self::new("updates.app_install_failed").with_param("reason", reason);
        if let Some(path) = path {
            told = told.with_param("path", path.display().to_string());
        }
        told.with_detail(error.to_string())
    }
}

/// The AppImage this program runs from. It is one only when the system itself says that the
/// folder of the program is that image: the variables alone can be those of another program, and
/// the file they name would be overwritten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningImage {
    file: PathBuf,
    id: FileId,
}

impl RunningImage {
    /// None for every other way to run, also for an image that was unpacked to run: it is not
    /// known then which file that was.
    pub fn of_this_program() -> Option<Self> {
        let file = own_image()?;
        let folder = std::env::var_os("APPDIR")?;
        let mounts = std::fs::read_to_string("/proc/self/mountinfo").ok()?;
        Self::find(&file, &folder, &mounts)
    }

    /// `folder` is where the image is mounted, and `mounts` has the form of
    /// `/proc/self/mountinfo`.
    pub fn find(file: &Path, folder: &OsStr, mounts: &str) -> Option<Self> {
        // The last one covers what was mounted at the same place before.
        let mount = mounts
            .lines()
            .filter_map(Mount::read)
            .rfind(|mount| OsStr::new(&mount.point) == folder)?;
        // The runtime of an AppImage names its mount after the file.
        let is_the_image = mount.kind.starts_with("fuse")
            && file.is_absolute()
            && file.file_name() == Some(OsStr::new(&mount.source));
        is_the_image.then_some(())?;
        Some(Self {
            file: file.to_owned(),
            id: FileId::of(file).ok()?,
        })
    }

    /// Before anything is fetched: whether the new version could be put there.
    pub fn check(&self) -> Result<(), AppInstallError> {
        self.check_file()?;
        make_beside(&self.file, &self.name_of_the_new())
            .map(drop)
            .map_err(|error| self.not_written(&error))
    }

    /// At the start: a write that was cut off by the end of the app could not clean up.
    pub fn remove_leftover(&self) {
        if let Err(error) = remove_beside(&self.file, &self.name_of_the_new()) {
            tracing::warn!(kind = %error.kind(), "a new version that was not finished stays");
        }
    }

    /// The new version until it is whole. Always the same, so that it is found again.
    fn name_of_the_new(&self) -> OsString {
        let mut name = OsString::from(".");
        name.push(self.file.file_name().unwrap_or_default());
        name.push(".moonreel-new");
        name
    }

    /// Puts `image` in the place of the file, at once or not at all. What runs goes on from the
    /// old file.
    pub fn replace(&self, image: &[u8]) -> Result<(), AppInstallError> {
        if !is_an_appimage(image) {
            return Err(AppInstallError::Signature("it is not an AppImage".into()));
        }
        self.check_file()?;
        make_beside(&self.file, &self.name_of_the_new())
            .and_then(|new| put_in_place(new, &self.file, image))
            .map_err(|error| self.not_written(&error))
    }

    /// Somebody can have put another file there since the start, such as a newer version.
    fn check_file(&self) -> Result<(), AppInstallError> {
        match FileId::of(&self.file) {
            Ok(id) if id == self.id => Ok(()),
            _ => Err(AppInstallError::Replaced(self.file.clone())),
        }
    }

    fn not_written(&self, error: &io::Error) -> AppInstallError {
        match error.kind() {
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
                AppInstallError::NotWritable {
                    path: self.file.clone(),
                    detail: error.kind().to_string(),
                }
            }
            kind => AppInstallError::Disk(kind.to_string()),
        }
    }
}

/// A program of Linux with the mark of the second kind of AppImage.
fn is_an_appimage(content: &[u8]) -> bool {
    content.starts_with(b"\x7fELF") && content.get(8..11) == Some(b"AI\x02")
}

/// Which file it is, whatever its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileId {
    device: u64,
    inode: u64,
}

impl FileId {
    #[cfg(unix)]
    fn of(file: &Path) -> io::Result<Self> {
        use std::os::unix::fs::MetadataExt;
        let found = std::fs::metadata(file)?;
        if !found.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Self {
            device: found.dev(),
            inode: found.ino(),
        })
    }

    /// There are no AppImages elsewhere.
    #[cfg(not(unix))]
    fn of(_file: &Path) -> io::Result<Self> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// One line of `/proc/self/mountinfo`.
struct Mount {
    point: String,
    kind: String,
    source: String,
}

impl Mount {
    fn read(line: &str) -> Option<Self> {
        // An unknown number of fields stands before the dash.
        let (place, what) = line.split_once(" - ")?;
        let mut what = what.split(' ');
        Some(Self {
            point: unescaped(place.split(' ').nth(4)?),
            kind: what.next()?.into(),
            source: unescaped(what.next()?),
        })
    }
}

/// The kernel writes a space, a tab, a line break and a backslash as their number.
fn unescaped(field: &str) -> String {
    [
        ("\\040", " "),
        ("\\011", "\t"),
        ("\\012", "\n"),
        ("\\134", "\\"),
    ]
    .iter()
    .fold(field.to_owned(), |text, (number, sign)| {
        text.replace(number, sign)
    })
}

#[cfg(all(test, unix))]
#[path = "image_test.rs"]
mod image_test;
