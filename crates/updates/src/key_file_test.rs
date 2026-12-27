// SPDX-License-Identifier: GPL-3.0-or-later

use minisign::{KeyAlgorithm, KeyPair};

use crate::key_file::{KeyLines, keys};

/// Files as they are in the repository until the maintainer has made the keys.
const CURRENT: &str = include_str!("../../../engine/manifest/keys/current.pub");
const SPARE: &str = include_str!("../../../engine/manifest/keys/spare.pub");
const PLACEHOLDER: &str = "PLACEHOLDER: not a key.\n";

fn file(algorithm: KeyAlgorithm) -> String {
    let pair = KeyPair::generate_unencrypted_keypair(algorithm).unwrap();
    pair.pk.to_box().unwrap().to_string()
}

#[test]
fn the_files_in_the_repository_can_be_read() {
    assert!(keys(CURRENT, SPARE, false).is_ok());
}

#[test]
fn a_build_without_keys_trusts_no_list_and_is_never_published() {
    let none = KeyLines {
        current: String::new(),
        spare: String::new(),
    };
    assert_eq!(keys(PLACEHOLDER, PLACEHOLDER, false), Ok(none));
    assert!(keys(PLACEHOLDER, PLACEHOLDER, true).is_err());
}

#[test]
fn both_keys_are_needed_and_differ() {
    let (current, spare) = (file(KeyAlgorithm::Ed25519), file(KeyAlgorithm::Ed25519));

    let read = keys(&current, &spare, true).unwrap();
    assert_eq!(current.lines().nth(1), Some(read.current.as_str()));
    assert_eq!(spare.lines().nth(1), Some(read.spare.as_str()));
    assert!(keys(&current, &current, false).is_err());
    assert!(keys(&current, PLACEHOLDER, false).is_err());
    assert!(keys(PLACEHOLDER, &spare, false).is_err());
}

#[test]
fn what_is_no_ed25519_public_key_is_refused() {
    let good = file(KeyAlgorithm::Ed25519);
    let new_default = file(KeyAlgorithm::default());
    let pair = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
    let secret = pair.sk.to_box(None).unwrap().to_string();
    let twice = format!("{good}{good}");
    let cut = &good[..good.trim_end().len() - 4];

    for bad in [&new_default, &secret, &twice, cut, "", "RW", "no key yet"] {
        assert!(keys(&good, bad, false).is_err(), "{bad}");
        assert!(keys(bad, &good, false).is_err(), "{bad}");
    }
}
