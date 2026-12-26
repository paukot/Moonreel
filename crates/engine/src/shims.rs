// SPDX-License-Identifier: GPL-3.0-or-later

//! The menu stand-ins of fallback mode (docs/04-engine-ani-cli.md, The menu stand-in).

use std::io;
use std::path::Path;

const SHIMS: [(&str, &[u8]); 2] = [
    ("rofi", include_bytes!("../../../engine/shims/rofi")),
    ("dmenu", include_bytes!("../../../engine/shims/dmenu")),
];

/// Puts the stand-ins into `folder` unless they are there, unchanged. Done before every
/// fallback run, for the same reason as the check of the pack: they are programs in a folder
/// that others can write to.
pub fn install(folder: &Path) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    for (name, bytes) in SHIMS {
        let path = folder.join(name);
        if std::fs::read(&path).is_ok_and(|found| found == bytes) && is_executable(&path) {
            continue;
        }
        // Another run may be starting the old one, so it is replaced in one step.
        let mut new = tempfile::NamedTempFile::new_in(folder)?;
        io::Write::write_all(&mut new, bytes)?;
        make_executable(new.as_file())?;
        new.persist(path)?;
    }
    Ok(())
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|found| found.permissions().mode() & 0o100 != 0)
}

#[cfg(unix)]
fn make_executable(file: &std::fs::File) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(std::fs::Permissions::from_mode(0o755))
}

/// Git for Windows goes by the first line of a file.
#[cfg(not(unix))]
fn is_executable(_: &Path) -> bool {
    true
}

#[cfg(not(unix))]
fn make_executable(_: &std::fs::File) -> io::Result<()> {
    Ok(())
}
