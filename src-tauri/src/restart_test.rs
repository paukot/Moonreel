// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::ThisProgram;

/// The new one makes its own image known. What is left of the old one would lead it, and what it
/// starts, into a folder that is gone.
#[test]
fn it_starts_in_the_home_folder_without_what_the_old_image_added() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let vars = [
        ("PATH", "/tmp/.mount_old/usr/bin:/usr/bin:/bin"),
        ("LD_LIBRARY_PATH", "/tmp/.mount_old/usr/lib"),
        ("APPDIR", "/tmp/.mount_old"),
        ("APPIMAGE", "/home/someone/Moonreel.AppImage"),
        ("APPIMAGE_EXTRACT_AND_RUN", "1"),
    ];
    let vars = vars.map(|(name, value)| (OsString::from(name), OsString::from(value)));

    let program = ThisProgram(Some("/usr/bin/env".into()));
    let mut command = program.command(vars, Some(&home)).unwrap();
    assert_eq!(command.get_current_dir(), Some(home.as_path()));
    let said = command.output().unwrap();

    let mut said: Vec<_> = str::from_utf8(&said.stdout).unwrap().lines().collect();
    said.sort_unstable();
    assert_eq!(said, ["APPIMAGE_EXTRACT_AND_RUN=1", "PATH=/usr/bin:/bin"]);
}

/// An AppImage goes on running after it was moved.
#[test]
fn only_a_file_that_is_there_and_may_be_run_can_start() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("Moonreel.AppImage");
    let can_start = |file: &Path| ThisProgram(Some(file.into())).can_start();
    let allow = |mode| fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
    fs::write(&file, "").unwrap();

    allow(0o750);
    assert!(can_start(&file));
    allow(0o640);
    assert!(!can_start(&file));
    allow(0o750);
    fs::rename(&file, folder.path().join("moved")).unwrap();
    assert!(!can_start(&file));
    assert!(!can_start(folder.path()));
    assert!(!ThisProgram(None).can_start());
}

#[test]
fn a_program_that_is_not_known_or_gone_is_an_error() {
    let start = |program: Option<&str>| {
        ThisProgram(program.map(Into::into)).start([], Some(Path::new("/nowhere")))
    };

    assert!(start(None).is_err());
    assert!(start(Some("/nowhere/moonreel")).is_err());
}
