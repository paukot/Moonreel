// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};

use moonreel_tools::discovery::Tool;
use moonreel_tools::managed::{ManagedTool, Program, Record, Store};
use tempfile::TempDir;

const TOOL: ManagedTool = ManagedTool::YtDlp;

fn record(version: &str) -> Record {
    Record {
        version: version.into(),
        sha256: "0".repeat(64),
        bin: vec![Program {
            name: "yt-dlp".into(),
            path: "bin/yt-dlp_linux".into(),
        }],
        installed_at: 0,
    }
}

fn install(store: &Store, version: &str, text: &str) {
    let staged = store.stage().unwrap();
    fs::create_dir(staged.files().join("bin")).unwrap();
    fs::write(staged.files().join("bin/yt-dlp_linux"), text).unwrap();
    store.commit(TOOL, staged, record(version)).unwrap();
}

fn version(store: &Store) -> Option<String> {
    Some(store.installed(TOOL)?.record.version)
}

fn text(store: &Store) -> String {
    let program = store.installed(TOOL).unwrap().program(Tool::YtDlp);
    fs::read_to_string(program.unwrap()).unwrap()
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn store() -> (TempDir, PathBuf, Store) {
    let data = TempDir::new().unwrap();
    let folder = data.path().join("tools");
    let store = Store::new(folder.clone());
    (data, folder, store)
}

#[test]
fn a_copy_is_there_once_it_is_committed() {
    let (_data, folder, store) = store();
    assert_eq!(version(&store), None);
    drop(store.stage().unwrap());
    assert_eq!(version(&store), None);

    install(&store, "1.0", "one");

    assert_eq!(version(&store).unwrap(), "1.0");
    let program = store.installed(TOOL).unwrap().program(Tool::YtDlp);
    assert_eq!(
        program.unwrap(),
        folder.join("yt-dlp/1.0/files/bin/yt-dlp_linux")
    );
    assert!(names(&folder.join(".partial")).is_empty());
}

#[test]
fn the_copy_installed_last_is_used_and_the_one_before_goes_at_the_next_start() {
    let (_data, folder, store) = store();
    // Within the same second, and the lower number last.
    install(&store, "2.0", "two");
    install(&store, "1.0", "one");
    assert_eq!(version(&store).unwrap(), "1.0");
    assert_eq!(names(&folder.join("yt-dlp")), ["1.0", "2.0"]);

    store.clean_up();

    assert_eq!(names(&folder.join("yt-dlp")), ["1.0"]);
    assert_eq!(version(&store).unwrap(), "1.0");
}

#[test]
fn the_same_version_can_be_installed_over_itself() {
    let (_data, folder, store) = store();
    install(&store, "1.0", "broken");
    install(&store, "1.0", "whole");
    assert_eq!(text(&store), "whole");
    assert!(names(&folder.join(".partial")).is_empty());
}

#[test]
fn what_was_not_finished_goes_at_the_start() {
    let (_data, folder, store) = store();
    install(&store, "1.0", "one");
    // As a crash leaves it.
    std::mem::forget(store.stage().unwrap());
    assert_eq!(names(&folder.join(".partial")).len(), 1);
    assert_eq!(version(&store).unwrap(), "1.0");

    store.clean_up();

    assert_eq!(names(&folder), ["yt-dlp"]);
    assert_eq!(names(&folder.join("yt-dlp")), ["1.0"]);
}

#[test]
fn removing_takes_every_copy_of_that_tool_only() {
    let (_data, folder, store) = store();
    install(&store, "1.0", "one");
    install(&store, "2.0", "two");
    let other = folder.join("ffmpeg/9.1/files");
    fs::create_dir_all(&other).unwrap();

    store.remove(TOOL).unwrap();
    store.remove(TOOL).unwrap();

    assert_eq!(version(&store), None);
    assert!(names(&folder.join("yt-dlp")).is_empty());
    assert!(other.is_dir());
}

/// The folder cannot be changed, as after a run of the app by the administrator. For the
/// administrator every folder can be.
#[cfg(unix)]
#[test]
fn a_copy_that_cannot_be_deleted_stays_in_use_or_is_let_go_and_says_which() {
    use moonreel_tools::managed::RemoveError;
    use std::os::unix::fs::PermissionsExt;
    let (_data, folder, store) = store();
    install(&store, "1.0", "one");
    let lock = |path: &Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    let copy = folder.join("yt-dlp/1.0");
    lock(&copy, 0o555);
    if fs::write(copy.join("probe"), "").is_ok() {
        return;
    }

    let error = store.remove(TOOL).unwrap_err();
    assert!(matches!(error, RemoveError::StillThere(_)), "{error}");
    assert_eq!(version(&store).unwrap(), "1.0");

    lock(&copy, 0o755);
    lock(&copy.join("files"), 0o555);
    let error = store.remove(TOOL).unwrap_err();
    assert!(matches!(error, RemoveError::FilesLeft(_)), "{error}");
    assert_eq!(version(&store), None);

    lock(&copy.join("files"), 0o755);
    store.clean_up();
    assert!(names(&folder.join("yt-dlp")).is_empty());
}

#[test]
fn a_record_that_names_something_else_does_not_count() {
    let (_data, folder, store) = store();
    let copy = folder.join("yt-dlp/1.0");
    fs::create_dir_all(copy.join("files")).unwrap();
    let mut outside = record("1.0");
    outside.bin[0].path = "../../../../out".into();
    for bad in [
        serde_json::to_string(&outside).unwrap(),
        serde_json::to_string(&record("2.0")).unwrap(),
        "{".into(),
    ] {
        fs::write(copy.join("installed.json"), &bad).unwrap();
        assert_eq!(version(&store), None, "{bad}");
    }
}

#[test]
fn a_version_that_is_no_folder_name_is_not_written() {
    let (data, _folder, store) = store();
    for bad in ["../../out", "", "a/b", ".."] {
        let staged = store.stage().unwrap();
        store.commit(TOOL, staged, record(bad)).unwrap_err();
    }
    assert_eq!(names(data.path()), ["tools"]);
}

#[cfg(unix)]
#[test]
fn a_link_among_the_copies_is_neither_followed_nor_emptied() {
    let (data, folder, store) = store();
    let outside = data.path().join("1.0");
    fs::create_dir_all(outside.join("files")).unwrap();
    let json = serde_json::to_string(&record("1.0")).unwrap();
    fs::write(outside.join("installed.json"), json).unwrap();
    fs::create_dir_all(folder.join("yt-dlp")).unwrap();
    std::os::unix::fs::symlink(&outside, folder.join("yt-dlp/1.0")).unwrap();

    assert_eq!(version(&store), None);
    store.remove(TOOL).unwrap();
    store.clean_up();

    assert_eq!(names(&outside), ["files", "installed.json"]);
}

/// The data folder can be a link to a folder with other things in it.
#[test]
fn only_what_moonreel_has_installed_is_deleted() {
    let (_data, folder, store) = store();
    install(&store, "1.0", "one");
    install(&store, "2.0", "two");
    let mine = [
        "yt-dlp/bin/yt-dlp",
        "yt-dlp/notes/kept",
        ".partial/mine/file",
        ".partial/.tmpAbc123/file",
    ];
    for file in mine.map(|file| folder.join(file)) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "the user's").unwrap();
    }
    let gone = || -> Vec<&str> {
        mine.into_iter()
            .filter(|file| !folder.join(file).exists())
            .collect()
    };

    store.clean_up();
    assert_eq!(gone(), Vec::<&str>::new(), "after the start");
    assert!(!folder.join("yt-dlp/1.0").exists());
    store.remove(TOOL).unwrap();
    assert_eq!(gone(), Vec::<&str>::new(), "after removing the tool");
    assert!(!folder.join("yt-dlp/2.0").exists());
}
