// SPDX-License-Identifier: GPL-3.0-or-later

//! The menu stand-ins of fallback mode (docs/04-engine-ani-cli.md, The menu stand-in).

use std::io;
use std::path::Path;

const SHIMS: [(&str, &[u8]); 2] = [
    ("rofi", include_bytes!("../../../engine/shims/rofi")),
    ("dmenu", include_bytes!("../../../engine/shims/dmenu")),
];

/// Writes the stand-ins into `folder`, a new one for each run. It is the first on `PATH`, so a
/// folder that stays would offer its other files to the script as `sed` or `curl`.
pub fn write(folder: &Path) -> io::Result<()> {
    std::fs::create_dir(folder)?;
    for (name, bytes) in SHIMS {
        let path = folder.join(name);
        std::fs::write(&path, bytes)?;
        make_executable(&path)?;
    }
    Ok(())
}

#[cfg(unix)]
fn make_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

/// Git for Windows goes by the first line of a file.
#[cfg(not(unix))]
fn make_executable(_: &Path) -> io::Result<()> {
    Ok(())
}
