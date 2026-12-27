// SPDX-License-Identifier: GPL-3.0-or-later

//! Which lists count (docs/12-updates.md, Verification).

use minisign_verify::{PublicKey, Signature};

use crate::error::UpdatesError;
use crate::manifest::Manifest;

/// Ends the signature and begins the JSON.
const BETWEEN: &[u8] = b"\n\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignedBy {
    Current,
    Spare,
}

impl SignedBy {
    /// As `engine_manifest.signed_by` holds it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Spare => "spare",
        }
    }
}

/// The keys that may sign a list.
#[derive(Clone)]
pub struct Keys(Vec<(SignedBy, PublicKey)>);

impl Keys {
    /// The keys compiled into this build. Without them no list is trusted and none is asked for.
    pub fn of_this_build() -> Self {
        Self::new(
            env!("MOONREEL_MANIFEST_KEY"),
            env!("MOONREEL_MANIFEST_SPARE_KEY"),
        )
    }

    /// From the key lines of two `.pub` files. A line that is no key is no key here either.
    pub fn new(current: &str, spare: &str) -> Self {
        let lines = [(SignedBy::Current, current), (SignedBy::Spare, spare)];
        Self(
            lines
                .into_iter()
                .filter_map(|(name, line)| Some((name, PublicKey::from_base64(line).ok()?)))
                .collect(),
        )
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Reads a signed list. Nothing of the JSON is looked at before its signature fits.
    pub fn open(&self, signed: &[u8]) -> Result<SignedList, UpdatesError> {
        let at = signed
            .windows(BETWEEN.len())
            .position(|bytes| bytes == BETWEEN)
            .ok_or(UpdatesError::SignatureInvalid)?;
        let json = &signed[at + BETWEEN.len()..];
        let signature = std::str::from_utf8(&signed[..at])
            .ok()
            .and_then(|text| Signature::decode(text).ok())
            .ok_or(UpdatesError::SignatureInvalid)?;
        let (signed_by, _) = self
            .0
            .iter()
            .find(|(_, key)| key.verify(json, &signature, false).is_ok())
            .ok_or(UpdatesError::SignatureInvalid)?;
        Ok(SignedList {
            manifest: Manifest::read(json)?,
            signed_by: *signed_by,
        })
    }
}

/// A list whose signature was checked. There is no other way to a [`Manifest`].
#[derive(Debug, Clone, PartialEq)]
pub struct SignedList {
    pub manifest: Manifest,
    pub signed_by: SignedBy,
}

impl SignedList {
    /// Whether this one replaces `kept`; false when it says nothing new.
    ///
    /// The spare key signs only once the current one is lost or stolen. From then on the
    /// current key is worth nothing here, and the numbers it has used do not count: whoever
    /// stole it could have used them up.
    pub fn replaces(&self, kept: Option<&Self>, lowest: u64) -> Result<bool, UpdatesError> {
        let sequence = self.manifest.sequence;
        if sequence < lowest {
            return Err(UpdatesError::ManifestRollback);
        }
        let Some(kept) = kept else {
            return Ok(true);
        };
        match (kept.signed_by, self.signed_by) {
            (SignedBy::Spare, SignedBy::Current) => Err(UpdatesError::SignatureInvalid),
            (SignedBy::Current, SignedBy::Spare) => Ok(true),
            _ if sequence < kept.manifest.sequence => Err(UpdatesError::ManifestRollback),
            _ => Ok(sequence > kept.manifest.sequence),
        }
    }
}
