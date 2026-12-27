// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the public key for new versions of the app from `tauri.conf.json`. Used by the build
//! script, and by the host only for its test.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign_verify::PublicKey;

/// The key as the file has it: a whole `.pub` file of minisign in base64, as `tauri signer
/// generate` writes it. Empty in a build that looks for no new version, which one that is
/// published may not be.
pub fn key(configuration: &str, publish: bool) -> Result<String, String> {
    let problem = |what: &str| format!("src-tauri/tauri.conf.json, plugins.updater.pubkey: {what}");
    let configuration: serde_json::Value =
        serde_json::from_str(configuration).map_err(|error| problem(&error.to_string()))?;
    let key = configuration
        .pointer("/plugins/updater/pubkey")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| problem("not there"))?;
    if key.is_empty() {
        return if publish {
            Err(problem(
                "a published build needs the key, see docs/12-updates.md, Keys",
            ))
        } else {
            Ok(String::new())
        };
    }
    let is_a_key = STANDARD
        .decode(key)
        .ok()
        .and_then(|file| String::from_utf8(file).ok())
        // The first two bytes name the algorithm.
        .filter(|file| {
            file.lines()
                .nth(1)
                .is_some_and(|line| line.starts_with("RW"))
        })
        .is_some_and(|file| PublicKey::decode(&file).is_ok());
    if is_a_key {
        Ok(key.into())
    } else {
        Err(problem("not what `tauri signer generate` writes"))
    }
}
