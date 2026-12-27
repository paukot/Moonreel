// SPDX-License-Identifier: GPL-3.0-or-later

//! The licences About shows (docs/13-legal-and-distribution.md, Third-party components). The
//! build collects the list into the app's resources (`scripts/third-party.mjs`); a run that was
//! not built that way has none.

use std::fs;
use std::io;
use std::path::Path;

use moonreel_common::error::CommandError;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Default, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct Licences {
    /// Empty where the build made no list.
    packages: Vec<LicensedPackage>,
    /// Each text once. A package names its own by their place here.
    texts: Vec<String>,
    /// The licence of Moonreel itself.
    #[serde(default)]
    licence: String,
}

#[derive(Debug, Deserialize, Serialize, TS)]
#[ts(export)]
pub struct LicensedPackage {
    name: String,
    version: String,
    licence: String,
    texts: Vec<u32>,
}

/// Reads them from the `notices` folder of the app's resources.
pub fn read(folder: &Path) -> Result<Licences, CommandError> {
    let list = match file(&folder.join("third-party.json"))? {
        Some(list) => serde_json::from_str(&list).map_err(|error| {
            CommandError::internal(format!("the licence list cannot be read: {error}"))
        })?,
        None => Licences::default(),
    };
    Ok(Licences {
        licence: file(&folder.join("LICENSE"))?.unwrap_or_default(),
        ..list
    })
}

/// None where there is no such file.
fn file(path: &Path) -> Result<Option<String>, CommandError> {
    match fs::read_to_string(path) {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(CommandError::internal(format!(
            "a licence file cannot be read: {}",
            error.kind()
        ))),
    }
}

#[cfg(test)]
#[path = "licences_test.rs"]
mod licences_test;
