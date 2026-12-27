// SPDX-License-Identifier: GPL-3.0-or-later

//! The command that installs the players where the distribution's own package manager is the
//! right source (docs/11-platforms-and-packaging.md, Linux package commands).

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstallCommand {
    /// "arch", "debian", "fedora" or "opensuse".
    pub family: &'static str,
    pub command: &'static str,
}

/// Where the programs of a system come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packages {
    ByCommand(InstallCommand),
    /// Its root is read-only, so the package manager is not the way in.
    Image,
    Unknown,
}

impl Packages {
    pub fn command(self) -> Option<InstallCommand> {
        match self {
            Self::ByCommand(command) => Some(command),
            Self::Image | Self::Unknown => None,
        }
    }
}

/// For this system. None on one that runs from an image, and where the distribution is not known.
pub async fn install_command() -> Option<InstallCommand> {
    of_system(Path::new("/")).await.command()
}

/// For the system whose files are in `root`.
pub async fn of_system(root: &Path) -> Packages {
    // How OSTree marks a system that it has started, whatever `os-release` says.
    let mark = root.join("run/ostree-booted");
    if tokio::fs::try_exists(mark).await.unwrap_or(false) {
        return Packages::Image;
    }
    let os_release = tokio::fs::read_to_string(root.join("etc/os-release")).await;
    os_release.map_or(Packages::Unknown, |text| of_release(&text))
}

/// The distribution's own name comes before those it says it is like.
pub fn of_release(os_release: &str) -> Packages {
    let value = |key: &str| {
        os_release
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .unwrap_or_default()
            .trim_matches(['"', '\''])
    };
    let names = || std::iter::once(value("ID")).chain(value("ID_LIKE").split_whitespace());
    let is_an_image = !value("OSTREE_VERSION").is_empty()
        || value("VARIANT_ID") == "transactional"
        || names().any(|name| matches!(name, "steamos" | "opensuse-microos"));
    if is_an_image {
        return Packages::Image;
    }
    names()
        .find_map(of_name)
        .map_or(Packages::Unknown, Packages::ByCommand)
}

fn of_name(name: &str) -> Option<InstallCommand> {
    let (family, command) = match name {
        "arch" | "cachyos" | "manjaro" => ("arch", "sudo pacman -S --needed mpv yt-dlp ffmpeg"),
        "debian" | "ubuntu" | "linuxmint" => ("debian", "sudo apt install mpv yt-dlp ffmpeg"),
        "fedora" => ("fedora", "sudo dnf install mpv yt-dlp ffmpeg"),
        "opensuse" | "opensuse-leap" | "opensuse-tumbleweed" | "suse" => {
            ("opensuse", "sudo zypper install mpv yt-dlp ffmpeg")
        }
        _ => return None,
    };
    Some(InstallCommand { family, command })
}
