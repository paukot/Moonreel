// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::fs;

use moonreel_engine::pack::{Bundled, ListedPack, Pack, PackOrigin, Trust};
use moonreel_engine::{EngineError, ModeScope};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const SCRIPT: &str = "#!/bin/sh\n# script\n";
const BRIDGE: &str = "#!/bin/sh\n# bridge\n";

fn hash(text: &str) -> String {
    hex::encode(Sha256::digest(text))
}

struct Fixture {
    folder: TempDir,
    description: Value,
    trust: Trust,
}

impl Fixture {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        fs::write(folder.path().join("ani-cli"), SCRIPT).unwrap();
        fs::write(folder.path().join("moonreel-bridge.sh"), BRIDGE).unwrap();
        Self {
            folder,
            description: json!({
                "id": "1.0.0-made-up-1",
                "ani_cli_version": "1.0.0",
                "ani_cli_commit": "0123456789012345678901234567890123456789",
                "ani_cli_sha256": hash(SCRIPT),
                "provider": "made-up",
                "bridge_protocol": 1,
                "bridge_sha256": hash(BRIDGE),
                "mode_scope": "links",
                "min_app_version": "0.1.0",
                "origin": "signed",
                "installed_at": "2026-12-26T00:00:00Z",
                "added_later": true
            }),
            trust: Trust {
                packs: vec![ListedPack {
                    id: "1.0.0-made-up-1".into(),
                    ani_cli_sha256: hash(SCRIPT),
                    bridge_sha256: Some(hash(BRIDGE)),
                    selftest_title: String::new(),
                }],
                accepted: Vec::new(),
            },
        }
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.folder.path().join(name), text).unwrap();
    }

    async fn load(&self) -> Result<Pack, EngineError> {
        self.write("pack.json", &self.description.to_string());
        Pack::load(self.folder.path().to_owned()).await
    }

    async fn check(&self) -> Result<(), EngineError> {
        self.load().await?.verify(&self.trust).await
    }
}

fn is_invalid(result: Result<(), EngineError>) -> bool {
    matches!(result, Err(EngineError::PackInvalid { pack, .. }) if !pack.is_empty())
}

#[tokio::test]
async fn an_untouched_pack_passes() {
    let fixture = Fixture::new();
    assert_eq!(fixture.check().await, Ok(()));
    let pack = fixture.load().await.unwrap();
    assert_eq!(pack.info.mode_scope, ModeScope::Links);
    assert!(pack.bridge().is_some());
}

#[tokio::test]
async fn a_changed_or_missing_file_is_refused() {
    for name in ["ani-cli", "moonreel-bridge.sh"] {
        let fixture = Fixture::new();
        fixture.write(name, "#!/bin/sh\n# something else\n");
        assert!(is_invalid(fixture.check().await), "{name}");

        fs::remove_file(fixture.folder.path().join(name)).unwrap();
        assert!(is_invalid(fixture.check().await), "{name}");
    }
}

#[tokio::test]
async fn a_change_after_loading_is_noticed() {
    let fixture = Fixture::new();
    let pack = fixture.load().await.unwrap();
    assert_eq!(pack.verify(&fixture.trust).await, Ok(()));

    fixture.write("ani-cli", "#!/bin/sh\n# something else\n");

    assert!(is_invalid(pack.verify(&fixture.trust).await));
}

#[tokio::test]
async fn a_description_that_fits_the_change_does_not_help() {
    let mut fixture = Fixture::new();
    let changed = "#!/bin/sh\n# something else\n";
    fixture.write("moonreel-bridge.sh", changed);
    fixture.description["bridge_sha256"] = hash(changed).into();
    assert!(is_invalid(fixture.check().await));

    // Nor does leaving the bridge out, or a pack nobody knows.
    let mut fixture = Fixture::new();
    fixture.description["bridge_sha256"] = Value::Null;
    assert!(is_invalid(fixture.check().await));

    let mut fixture = Fixture::new();
    fixture.trust.packs.clear();
    assert!(is_invalid(fixture.check().await));
}

#[tokio::test]
async fn an_untested_pack_runs_once_its_script_was_accepted_and_has_no_bridge() {
    let mut fixture = Fixture::new();
    fixture.trust.packs.clear();
    fixture.trust.accepted = vec![hash(SCRIPT)];
    fixture.description["origin"] = "untested".into();
    assert!(is_invalid(fixture.check().await));

    let fields = fixture.description.as_object_mut().unwrap();
    fields.remove("bridge_sha256");
    fields.remove("mode_scope");
    assert_eq!(fixture.check().await, Ok(()));
    let pack = fixture.load().await.unwrap();
    assert_eq!(pack.bridge(), None);
    assert_eq!(pack.info.mode_scope, ModeScope::All);

    // Its own word is not enough, nor is the acceptance of another script.
    fixture.trust.accepted = vec![hash(BRIDGE)];
    assert!(is_invalid(fixture.check().await));
}

#[tokio::test]
async fn an_unreadable_description_is_an_invalid_pack() {
    let fixture = Fixture::new();
    let folder = fixture.folder.path().to_owned();
    assert!(is_invalid(Pack::load(folder.clone()).await.map(|_| ())));

    fixture.write("pack.json", "{");
    assert!(is_invalid(Pack::load(folder).await.map(|_| ())));
}

/// For a pack that no list of this build names: a made-up one, or one about to be released.
#[tokio::test]
async fn a_list_can_be_made_from_what_a_bundled_pack_says_about_itself() {
    let mut fixture = Fixture::new();
    fixture.description["origin"] = "bundled".into();
    let mut info = fixture.load().await.unwrap().info;

    let list = Bundled::describing(&info, "a title".into()).unwrap();

    assert!(list.is_described_by(&info));
    assert_eq!(list.selftest_title, "a title");
    assert_eq!(list.trusted().bridge_sha256, Some(hash(BRIDGE)));
    info.origin = PackOrigin::Signed;
    assert_eq!(Bundled::describing(&info, String::new()), None);
    info.origin = PackOrigin::Bundled;
    info.bridge_sha256 = None;
    assert_eq!(Bundled::describing(&info, String::new()), None);
}
