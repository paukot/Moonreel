// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! What `npm run canary` accepts as its argument. The canary itself is never run by a test.

use std::fs;
use std::path::{Path, PathBuf};

use moonreel_engine::pack::Bundled;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

use crate::pack::{Chosen, choose};

#[path = "../examples/canary/pack.rs"]
mod pack;

const SCRIPT: &str = "#!/bin/sh\n# script\n";
const BRIDGE: &str = "#!/bin/sh\n# bridge\n";

fn hash(text: &str) -> String {
    hex::encode(Sha256::digest(text))
}

fn write(parent: &Path, change: Value) -> PathBuf {
    let mut description = json!({
        "id": "1.0-made-up-1", "ani_cli_version": "1.0", "ani_cli_commit": "0123",
        "ani_cli_sha256": hash(SCRIPT), "provider": "made-up", "bridge_protocol": 1,
        "bridge_sha256": hash(BRIDGE), "mode_scope": "links", "min_app_version": "0.1.0",
        "origin": "signed", "installed_at": "2026-12-26T00:00:00Z"
    });
    let changes = change.as_object().unwrap().clone();
    description.as_object_mut().unwrap().extend(changes);
    let folder = parent.join(description["id"].as_str().unwrap());
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("ani-cli"), SCRIPT).unwrap();
    fs::write(folder.join("moonreel-bridge.sh"), BRIDGE).unwrap();
    fs::write(folder.join("pack.json"), description.to_string()).unwrap();
    folder
}

async fn chosen(folder: &Path) -> Result<Chosen, String> {
    let argument = Some(folder.as_os_str().to_owned());
    choose(argument).await.map_err(|error| error.to_string())
}

#[tokio::test]
async fn an_installed_signed_pack_is_taken() {
    let parent = TempDir::new().unwrap();
    let folder = write(parent.path(), json!({}));

    let pack = chosen(&folder).await.unwrap();

    assert_eq!(pack.listed.packs[0].id, "1.0-made-up-1");
    assert_eq!(pack.row(true).origin, "signed");
    let packs = parent.path().join("packs");
    pack.install(&packs).unwrap();
    let copy = packs.join("1.0-made-up-1/ani-cli");
    assert_eq!(fs::read_to_string(copy).unwrap(), SCRIPT);
}

#[tokio::test]
async fn a_pack_made_like_the_bundled_one_is_taken_from_its_place() {
    let parent = TempDir::new().unwrap();
    let folder = write(parent.path(), json!({ "origin": "bundled" }));

    let pack = chosen(&folder).await.unwrap();

    assert_eq!(pack.bundled.id, "1.0-made-up-1");
    assert_eq!(pack.resources, parent.path());
    assert!(pack.listed.packs.is_empty() && pack.installed.is_none());
}

#[tokio::test]
async fn anything_else_is_refused() {
    let parent = TempDir::new().unwrap();
    let built = Bundled::read().unwrap().id;
    let folder = write(parent.path(), json!({ "id": built }));
    assert!(chosen(&folder).await.is_err(), "another pack with the ID");

    let folder = write(parent.path(), json!({ "ani_cli_sha256": hash("other") }));
    assert!(chosen(&folder).await.is_err(), "a changed script");

    let folder = write(parent.path(), json!({}));
    let renamed = parent.path().join("renamed");
    fs::rename(folder, &renamed).unwrap();
    assert!(chosen(&renamed).await.is_err(), "another folder name");
    assert!(chosen(&parent.path().join("missing")).await.is_err());
}
