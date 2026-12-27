// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::names::{is_folder_name, is_inner_path};
use serde::Deserialize;

/// Also read by the test of `engine/manifest/rules.mjs`: what the builder lets through and the
/// app leaves out would be missing without anyone noticing.
const NAMES: &str = include_str!("../../../engine/fixtures/manifest/names.json");

#[derive(Deserialize)]
struct Names {
    folders: Cases,
    paths: Cases,
}

#[derive(Deserialize)]
struct Cases {
    good: Vec<String>,
    bad: Vec<String>,
}

impl Cases {
    fn check(&self, accepts: impl Fn(&str) -> bool) {
        assert!(!self.good.is_empty() && !self.bad.is_empty());
        for good in &self.good {
            assert!(accepts(good), "{good:?}");
        }
        for bad in &self.bad {
            assert!(!accepts(bad), "{bad:?}");
        }
    }
}

#[test]
fn names_of_folders_and_paths_inside_an_archive() {
    let names: Names = serde_json::from_str(NAMES).unwrap();
    names.folders.check(is_folder_name);
    names.paths.check(is_inner_path);
}

#[test]
fn a_folder_name_has_at_most_64_letters() {
    assert!(is_folder_name(&"a".repeat(64)));
    assert!(!is_folder_name(&"a".repeat(65)));
}
