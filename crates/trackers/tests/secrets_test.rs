// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! Where a token is kept, with a keychain that comes and goes.

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use keyring::credential::{Credential, CredentialApi, CredentialBuilderApi};
use moonreel_storage::TrackerKind;
use moonreel_trackers::secrets::{KeychainTokenStore, StoredTokens, TokenStore};
use tempfile::TempDir;

const MAL: TrackerKind = TrackerKind::Mal;

/// None while nothing answers.
type Kept = Option<HashMap<String, Vec<u8>>>;

#[derive(Clone, Default)]
struct Keychain {
    /// By the name of the entry.
    kept: Arc<Mutex<Kept>>,
    entry: String,
}

impl Keychain {
    fn with<T>(&self, what: impl FnOnce(&mut HashMap<String, Vec<u8>>) -> T) -> keyring::Result<T> {
        let mut kept = self.kept.lock().unwrap();
        let kept = kept.as_mut().ok_or_else(away)?;
        Ok(what(kept))
    }
}

fn away() -> keyring::Error {
    keyring::Error::NoStorageAccess("nobody answers".into())
}

impl CredentialApi for Keychain {
    fn set_secret(&self, secret: &[u8]) -> keyring::Result<()> {
        self.with(|kept| drop(kept.insert(self.entry.clone(), secret.to_vec())))
    }

    fn get_secret(&self) -> keyring::Result<Vec<u8>> {
        self.with(|kept| kept.get(&self.entry).cloned())?
            .ok_or(keyring::Error::NoEntry)
    }

    fn delete_credential(&self) -> keyring::Result<()> {
        self.with(|kept| kept.remove(&self.entry))?
            .map(drop)
            .ok_or(keyring::Error::NoEntry)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl CredentialBuilderApi for Keychain {
    fn build(&self, _: Option<&str>, _: &str, user: &str) -> keyring::Result<Box<Credential>> {
        Ok(Box::new(Self {
            kept: self.kept.clone(),
            entry: user.into(),
        }))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn token(access: &str) -> StoredTokens {
    StoredTokens {
        access_token: access.into(),
        refresh_token: None,
        expires_at: None,
        lasts_s: None,
    }
}

/// The keychain is one for the whole process, so there is one test.
#[test]
fn the_newest_token_counts_wherever_it_had_to_be_kept() {
    let keychain = Keychain::default();
    keyring::set_default_credential_builder(Box::new(keychain.clone()));
    let answers = |answers: bool| {
        let mut kept = keychain.kept.lock().unwrap();
        *kept = answers.then(HashMap::new);
    };
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("tokens.json");
    let store = KeychainTokenStore::new("moonreel", file.clone());
    let access = || store.get(MAL).unwrap().map(|tokens| tokens.access_token);
    let in_file = || std::fs::read_to_string(&file).unwrap();

    answers(true);
    store.set(MAL, &token("old")).unwrap();
    // It is locked when the token is renewed.
    let kept = keychain.kept.lock().unwrap().take();
    store.set(MAL, &token("new")).unwrap();
    assert_eq!(access().as_deref(), Some("new"));

    *keychain.kept.lock().unwrap() = kept;
    assert_eq!(access().as_deref(), Some("new"));
    assert!(!in_file().contains("new"), "it is in the keychain now");
    assert_eq!(access().as_deref(), Some("new"));

    let kept = keychain.kept.lock().unwrap().take();
    assert!(store.delete(MAL).is_err(), "it may still be there");
    *keychain.kept.lock().unwrap() = kept;
    store.delete(MAL).unwrap();
    assert_eq!(access(), None);
}
