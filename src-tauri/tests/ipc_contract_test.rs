// SPDX-License-Identifier: GPL-3.0-or-later

//! The names both sides of IPC use (docs/19-stack.md, Typed IPC). A command is named in
//! `generate_handler!`, in `build.rs`, in the capability of the main window and, for the
//! page, in a generated file. Without the middle two the page is refused at run time.

// clippy.toml reaches only `#[test]` functions, not the helpers beside them.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(file: &str) -> String {
    fs::read_to_string(root().join(file)).unwrap()
}

/// The text between `open` and the next `]`.
fn list<'a>(text: &'a str, open: &str) -> &'a str {
    let (_, rest) = text
        .split_once(open)
        .unwrap_or_else(|| panic!("no `{open}` found"));
    rest.split_once(']').unwrap().0
}

/// The single-quoted or double-quoted words of a list.
fn quoted(list: &str) -> BTreeSet<String> {
    list.split(['"', '\''])
        .skip(1)
        .step_by(2)
        .map(String::from)
        .collect()
}

fn registered() -> BTreeSet<String> {
    let lib = read("src-tauri/src/lib.rs");
    let without_comments: String = lib
        .lines()
        .map(|line| line.split("//").next().unwrap())
        .collect();
    list(&without_comments, "generate_handler![")
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| entry.rsplit("::").next().unwrap().to_string())
        .collect()
}

#[test]
fn build_rs_names_every_registered_command() {
    let build = read("src-tauri/build.rs");

    assert_eq!(quoted(list(&build, "COMMANDS: &[&str] = &[")), registered());
}

#[test]
fn the_main_window_is_granted_every_registered_command_and_no_other() {
    let capability: serde_json::Value =
        serde_json::from_str(&read("src-tauri/capabilities/main.json")).unwrap();
    let granted: BTreeSet<String> = capability["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|permission| permission.as_str()?.strip_prefix("allow-"))
        .map(|command| command.replace('-', "_"))
        .collect();

    assert_eq!(granted, registered());
}

#[test]
fn the_page_has_every_command_name() {
    let generated = read("src/api/commands.generated.ts");

    assert_eq!(
        quoted(list(&generated, "COMMAND_NAMES = [")),
        registered(),
        "run npm run gen:commands"
    );
}

#[test]
fn the_page_has_every_event_name() {
    let mut folders = vec![root().join("src-tauri/src")];
    for entry in fs::read_dir(root().join("crates")).unwrap() {
        folders.push(entry.unwrap().path().join("src"));
    }
    let mut declared = BTreeSet::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy();
            if !name.ends_with(".rs") || name.ends_with("_test.rs") {
                continue;
            }
            // Not line by line: rustfmt may put a long name on the next line.
            let source = fs::read_to_string(&path).unwrap();
            for value in source.split("_EVENT: &str =").skip(1) {
                let name = value.trim_start().strip_prefix('"');
                declared.extend(
                    name.and_then(|rest| rest.split_once('"'))
                        .map(|(name, _)| name.to_string()),
                );
            }
        }
    }
    let generated = read("src/api/events.generated.ts");

    assert_eq!(
        quoted(list(&generated, "EVENT_NAMES = [")),
        declared,
        "run npm run gen:commands"
    );
}
