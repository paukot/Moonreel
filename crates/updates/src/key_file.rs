// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the files in `engine/manifest/keys/`. Used by the build script, and by the crate only
//! for its test.

use minisign_verify::PublicKey;

const PLACEHOLDER: &str = "PLACEHOLDER";

/// The key lines, both empty when a build trusts no list.
#[derive(Debug, PartialEq, Eq)]
pub struct KeyLines {
    pub current: String,
    pub spare: String,
}

/// A build that is published needs both keys. Any other build without them trusts no list:
/// a list that only one key may sign could never be taken back from whoever steals it.
pub fn keys(current: &str, spare: &str, publish: bool) -> Result<KeyLines, String> {
    let lines = (key("current.pub", current)?, key("spare.pub", spare)?);
    match lines {
        (Some(current), Some(spare)) if current == spare => {
            Err("engine/manifest/keys: the spare key is the current one".into())
        }
        (Some(current), Some(spare)) => Ok(KeyLines { current, spare }),
        (None, None) if !publish => Ok(KeyLines {
            current: String::new(),
            spare: String::new(),
        }),
        _ => Err(
            "engine/manifest/keys: both public keys are needed, see engine/manifest/README.md"
                .into(),
        ),
    }
}

fn key(name: &str, text: &str) -> Result<Option<String>, String> {
    if text.starts_with(PLACEHOLDER) {
        return Ok(None);
    }
    let problem = |what: &str| Err(format!("engine/manifest/keys/{name}: {what}"));
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("untrusted comment:"));
    let (Some(line), None) = (lines.next(), lines.next()) else {
        return problem("not a public key of minisign");
    };
    // The first two bytes name the algorithm.
    if !line.starts_with("RW") {
        return problem("not an Ed25519 key, which `minisign -G -E` makes");
    }
    match PublicKey::from_base64(line) {
        Ok(_) => Ok(Some(line.into())),
        Err(_) => problem("not a public key of minisign"),
    }
}
