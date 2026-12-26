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

/// For this system. None where there is no `os-release`, which is everywhere but Linux.
pub async fn install_command() -> Option<InstallCommand> {
    of_system(Path::new("/")).await
}

/// For the system whose files are in `root`.
pub async fn of_system(root: &Path) -> Option<InstallCommand> {
    // How OSTree marks a system that it has started, whatever `os-release` says.
    if tokio::fs::try_exists(root.join("run/ostree-booted"))
        .await
        .ok()?
    {
        return None;
    }
    let os_release = tokio::fs::read_to_string(root.join("etc/os-release")).await;
    of_release(&os_release.ok()?)
}

/// The distribution's own name comes before those it says it is like.
pub fn of_release(os_release: &str) -> Option<InstallCommand> {
    let value = |key: &str| {
        os_release
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .unwrap_or_default()
            .trim_matches(['"', '\''])
    };
    let names = || std::iter::once(value("ID")).chain(value("ID_LIKE").split_whitespace());
    // Their root file system is read-only, so the package manager is not the way in.
    let is_an_image = !value("OSTREE_VERSION").is_empty()
        || value("VARIANT_ID") == "transactional"
        || names().any(|name| matches!(name, "steamos" | "opensuse-microos"));
    if is_an_image {
        return None;
    }
    names().find_map(of_name)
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
