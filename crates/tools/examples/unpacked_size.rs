// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout
)]

//! Unpacks a downloaded tool as the app does and prints the `unpacked_size` for its entry in
//! `engine/manifest/manifest.source.json` (engine/manifest/README.md). It starts nothing.
//!
//!     cargo run -p moonreel-tools --features managed --example unpacked_size -- <tool> <os> <arch> <file>

use std::fs::File;

use moonreel_tools::archive::{Shape, unpack};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

const SOURCE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../engine/manifest/manifest.source.json"
);

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [tool, os, arch, file] = arguments.as_slice() else {
        panic!("<tool> <os> <arch> <file>");
    };
    let source: Value = serde_json::from_reader(File::open(SOURCE).unwrap()).unwrap();
    let entry = source["tools"][tool]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["os"] == **os && entry["arch"] == **arch)
        .expect("the source has no such entry");
    let keep: Option<Vec<String>> = serde_json::from_value(entry["keep"].clone()).unwrap();
    let programs: Vec<&str> = entry["bin"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|program| program["path"].as_str())
        .collect();

    let folder = tempfile::tempdir().unwrap();
    let shape = Shape {
        archive: serde_json::from_value(entry["archive"].clone()).unwrap(),
        keep: keep.as_deref(),
        programs: &programs,
        largest: 1024 * 1024 * 1024,
    };
    let written = unpack(
        File::open(file).unwrap(),
        &shape,
        folder.path(),
        &CancellationToken::new(),
    )
    .unwrap();
    for program in programs {
        assert!(folder.path().join(program).is_file(), "no {program}");
    }
    println!("{written}");
}
