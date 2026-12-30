// SPDX-License-Identifier: GPL-3.0-or-later
// Only in tests, see the feature `test-support`.
#![allow(clippy::unwrap_used)]

//! Signatures for tests. The keys are made here, live as long as the test and sign nothing
//! that a real build would trust.

use minisign::{KeyAlgorithm, KeyPair};

/// Which of the two keys of a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignedBy {
    Current,
    Spare,
}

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
    /// The key as it is in a `.pub` file.
    pub fn line(&self, key: SignedBy) -> String {
        self.pair(key).pk.to_base64()
    }

    /// With this trusted comment, which is signed as well. As the file of the tool has it,
    /// with a line break at the end.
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
