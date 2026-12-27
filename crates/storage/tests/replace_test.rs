// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg(unix)]

use std::ffi::OsStr;
use std::fs;

use moonreel_storage::{make_beside, put_in_place};
use tempfile::TempDir;

/// Two Moonreels can run from one file, and neither knows of the other.
#[test]
fn only_the_file_that_was_written_is_put_in_place() {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("kept");
    fs::write(&file, "old").unwrap();
    let name = OsStr::new(".kept.new");

    let first = make_beside(&file, name).unwrap();
    let second = make_beside(&file, name).unwrap();
    assert!(put_in_place(first, &file, b"of the first").is_err());
    assert_eq!(fs::read(&file).unwrap(), b"old");

    put_in_place(second, &file, b"of the second").unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"of the second");
}
