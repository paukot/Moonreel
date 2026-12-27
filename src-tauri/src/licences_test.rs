// SPDX-License-Identifier: GPL-3.0-or-later

use serde_json::json;
use tempfile::TempDir;

use super::read;

#[test]
fn the_list_and_the_licence_of_the_app_are_read() {
    let folder = TempDir::new().unwrap();
    let list = json!({
        "packages": [{ "name": "a", "version": "1.0.0", "licence": "MIT", "texts": [0] }],
        "texts": ["the text"],
    });
    std::fs::write(folder.path().join("third-party.json"), list.to_string()).unwrap();
    std::fs::write(folder.path().join("LICENSE"), "GPL").unwrap();

    let read = serde_json::to_value(read(folder.path()).unwrap()).unwrap();

    assert_eq!(read["packages"], list["packages"]);
    assert_eq!(read["texts"], list["texts"]);
    assert_eq!(read["licence"], "GPL");
}

#[test]
fn a_run_that_made_no_list_has_none() {
    let folder = TempDir::new().unwrap();

    let read = serde_json::to_value(read(folder.path()).unwrap()).unwrap();

    assert_eq!(read, json!({ "packages": [], "texts": [], "licence": "" }));
}

#[test]
fn a_list_that_is_broken_is_told() {
    let folder = TempDir::new().unwrap();
    std::fs::write(folder.path().join("third-party.json"), "{").unwrap();

    assert_eq!(read(folder.path()).unwrap_err().code, "app.internal");
}
