// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use moonreel_common::error::CommandError;
use tempfile::TempDir;

use super::{AppInstallError, RunningImage};

const FOLDER: &str = "/tmp/.mount_MoonreAbCdEf";

/// As a kernel writes it, with the root before and something else after it.
fn mounts(kind: &str, source: &str) -> String {
    format!(
        "28 1 0:26 / / rw,relatime shared:1 - btrfs /dev/sda2 rw,space_cache=v2\n\
         812 28 0:71 / {FOLDER} ro,nosuid,nodev,relatime shared:444 - {kind} {source} ro,user_id=1000\n\
         813 28 0:72 / /mnt rw shared:9 - fuse.sshfs host: rw\n"
    )
}

fn find(file: &Path, mounts: &str) -> Option<RunningImage> {
    RunningImage::find(file, OsStr::new(FOLDER), mounts)
}

fn image(folder: &TempDir, name: &str) -> std::path::PathBuf {
    let file = folder.path().join(name);
    fs::write(&file, "the old one").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    file
}

fn new_image() -> Vec<u8> {
    [b"\x7fELF\x02\x01\x01\x00AI\x02".as_slice(), &[0; 64]].concat()
}

#[test]
fn only_the_file_that_is_mounted_as_the_folder_of_the_program_is_the_image() {
    let folder = TempDir::new().unwrap();
    let file = image(&folder, "Moonreel 1.AppImage");
    let source = "Moonreel\\0401.AppImage";
    let mounted = mounts(&format!("fuse.{source}"), source);
    assert!(find(&file, &mounted).is_some());

    // The variable names another program than the one that is mounted.
    assert_eq!(find(&image(&folder, "Editor.AppImage"), &mounted), None);
    // Unpacked to run: nothing is mounted there.
    assert_eq!(
        RunningImage::find(&file, OsStr::new("/tmp/appimage_extracted"), &mounted),
        None
    );
    // The name fits, but it is no image.
    assert_eq!(find(&file, &mounts("ext4", source)), None);
    assert_eq!(find(&file, ""), None);
    assert_eq!(
        find(Path::new("Moonreel 1.AppImage"), &mounted),
        None,
        "relative"
    );
    fs::remove_file(&file).unwrap();
    assert_eq!(find(&file, &mounted), None, "gone");
}

#[test]
fn a_new_image_takes_the_place_and_the_permissions() {
    let folder = TempDir::new().unwrap();
    let file = image(&folder, "Moonreel.AppImage");
    let running = find(
        &file,
        &mounts("fuse.Moonreel.AppImage", "Moonreel.AppImage"),
    )
    .unwrap();

    running.check().unwrap();
    running.replace(&new_image()).unwrap();
    assert_eq!(fs::read(&file).unwrap(), new_image());
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);

    // It is another file now, and not the one that runs.
    assert!(matches!(
        running.replace(&new_image()),
        Err(AppInstallError::Replaced(_))
    ));
}

#[test]
fn a_link_stays_a_link() {
    let folder = TempDir::new().unwrap();
    let file = image(&folder, "real");
    let link = folder.path().join("Moonreel.AppImage");
    symlink("real", &link).unwrap();
    let mounted = mounts("fuse.Moonreel.AppImage", "Moonreel.AppImage");

    find(&link, &mounted)
        .unwrap()
        .replace(&new_image())
        .unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(fs::read(&file).unwrap(), new_image());
}

#[test]
fn whatever_does_not_fit_leaves_the_old_one() {
    let folder = TempDir::new().unwrap();
    let file = image(&folder, "Moonreel.AppImage");
    let mounted = mounts("fuse.Moonreel.AppImage", "Moonreel.AppImage");
    let running = find(&file, &mounted).unwrap();
    let reason = |error: AppInstallError| {
        let told = serde_json::to_value(CommandError::from(error)).unwrap();
        assert_eq!(told["code"], "updates.app_install_failed");
        told["params"]["reason"].as_str().unwrap().to_owned()
    };

    // Signed or not, it would not start.
    for wrong in [b"".as_slice(), b"\x7fELF\x02\x01\x01\x00\0\0\0", b"AI\x02"] {
        assert_eq!(reason(running.replace(wrong).unwrap_err()), "signature");
    }

    fs::set_permissions(folder.path(), fs::Permissions::from_mode(0o555)).unwrap();
    // Whoever is not bound by permissions, such as in a container, cannot see this case.
    if fs::write(folder.path().join("probe"), "").is_err() {
        assert_eq!(reason(running.check().unwrap_err()), "not_writable");
        assert_eq!(
            reason(running.replace(&new_image()).unwrap_err()),
            "not_writable"
        );
    }
    fs::set_permissions(folder.path(), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"the old one");

    // Somebody else has put a newer one there.
    let newer = image(&folder, "newer");
    fs::rename(&newer, &file).unwrap();
    assert_eq!(reason(running.check().unwrap_err()), "replaced");
    assert_eq!(
        reason(running.replace(&new_image()).unwrap_err()),
        "replaced"
    );
    assert_eq!(fs::read(&file).unwrap(), b"the old one");
}
