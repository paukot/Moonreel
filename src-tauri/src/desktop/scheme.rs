// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes the browser hand `moonreel://` links to an AppImage. A package names the scheme in its
//! desktop file; an AppImage has none that the desktop sees
//! (docs/11-platforms-and-packaging.md, Desktop files and links).

use std::io;
use std::path::Path;
use std::process::Command;

use moonreel_tools::launch::launch;
use moonreel_tools::users_env::users_env;

use super::LAUNCHER_GRACE;

pub const FILE: &str = "dev.moonreel.client.links.desktop";
const SCHEME: &str = "x-scheme-handler/moonreel";

/// `data_home` is the folder that holds `applications`.
pub async fn register(image: &Path, data_home: &Path) -> io::Result<()> {
    let folder = data_home.join("applications");
    let file = folder.join(FILE);
    let entry = entry(image)?;
    if tokio::fs::read_to_string(&file).await.ok().as_ref() != Some(&entry) {
        tokio::fs::create_dir_all(&folder).await?;
        tokio::fs::write(&file, entry).await?;
    }
    let mut choose = Command::new("xdg-mime");
    choose.args(["default", FILE, SCHEME]);
    launch(
        vec![choose],
        &users_env(std::env::vars_os()),
        LAUNCHER_GRACE,
    )
    .await
}

/// It is in no menu: `install.sh` has an entry of its own for that.
fn entry(image: &Path) -> io::Result<String> {
    let image = image
        .to_str()
        .filter(|path| !path.contains(['\n', '\r']))
        .ok_or(io::ErrorKind::InvalidFilename)?;
    Ok(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Moonreel\n\
         Exec={} %u\n\
         NoDisplay=true\n\
         MimeType={SCHEME};\n",
        quoted(image)
    ))
}

/// As the Desktop Entry Specification has it: the quoting of an argument first, then that of a
/// text. A `%` would begin a field code.
fn quoted(argument: &str) -> String {
    let mut quoted = String::from('"');
    for letter in argument.chars() {
        match letter {
            '"' | '`' | '$' => quoted.extend(['\\', '\\', letter]),
            '\\' => quoted.push_str(r"\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(letter),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
#[path = "scheme_test.rs"]
mod scheme_test;
