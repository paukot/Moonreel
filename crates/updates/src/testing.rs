// SPDX-License-Identifier: GPL-3.0-or-later
// Only in tests, see the feature `test-support`.
#![allow(clippy::unwrap_used)]

//! Signed lists for tests. The keys are made here, live as long as the test and sign nothing
//! that a real build would trust.

use minisign::{KeyAlgorithm, KeyPair};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::verify::{Keys, SignedBy};

pub struct ThrowawayKeys {
    current: KeyPair,
    spare: KeyPair,
}

impl Default for ThrowawayKeys {
    fn default() -> Self {
        let new = || KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        Self {
            current: new(),
            spare: new(),
        }
    }
}

impl ThrowawayKeys {
    pub fn keys(&self) -> Keys {
        Keys::new(&self.line(SignedBy::Current), &self.line(SignedBy::Spare))
    }

    /// The key as it is in a `.pub` file.
    pub fn line(&self, key: SignedBy) -> String {
        self.pair(key).pk.to_base64()
    }

    /// The signature, an empty line and the JSON.
    pub fn sign(&self, key: SignedBy, list: &Value) -> Vec<u8> {
        let json = serde_json::to_vec_pretty(list).unwrap();
        [self.signature(key, &json).as_bytes(), b"\n", &json].concat()
    }

    /// As the file of the tool has it, with a line break at the end.
    pub fn signature(&self, key: SignedBy, bytes: &[u8]) -> String {
        self.signature_saying(key, bytes, "test")
    }

    /// With this trusted comment, which is signed as well.
    pub fn signature_saying(&self, key: SignedBy, bytes: &[u8], comment: &str) -> String {
        let pair = self.pair(key);
        let signed = minisign::sign(Some(&pair.pk), &pair.sk, bytes, Some(comment), None);
        format!("{}\n", signed.unwrap().to_string().trim_end())
    }

    fn pair(&self, key: SignedBy) -> &KeyPair {
        match key {
            SignedBy::Current => &self.current,
            SignedBy::Spare => &self.spare,
        }
    }
}

pub fn list(sequence: u64, packs: &[Value]) -> Value {
    json!({
        "schema": 1,
        "sequence": sequence,
        "generated_at": "2026-12-01T00:00:00Z",
        "packs": packs,
    })
}

/// An entry for these files, which `server` gives as `/<id>/ani-cli` and
/// `/<id>/moonreel-bridge.sh`.
pub fn pack(id: &str, server: &str, script: &[u8], bridge: Option<&[u8]>) -> Value {
    let file = |name: &str, bytes: &[u8]| {
        json!({
            "urls": [format!("{server}/{id}/{name}")],
            "sha256": hex::encode(Sha256::digest(bytes)),
            "size": bytes.len(),
        })
    };
    let mut entry = json!({
        "id": id,
        "state": "current",
        "released_at": "2026-12-01T00:00:00Z",
        "min_app_version": "0.1.0",
        "ani_cli_version": "9.9.9",
        "ani_cli_commit": "0123456789012345678901234567890123456789",
        "provider": "made-up",
        "mode_scope": "links",
        "ani_cli": file("ani-cli", script),
        "selftest_title": "made-up title",
    });
    if let Some(bridge) = bridge {
        entry["bridge"] = file("moonreel-bridge.sh", bridge);
        entry["bridge"]["protocol"] = json!(1);
    }
    entry
}
