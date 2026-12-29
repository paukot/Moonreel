// SPDX-License-Identifier: GPL-3.0-or-later

//! The sign-ins that were started and not finished yet
//! (docs/08-metadata-and-trackers.md, Signing in). An answer is taken only for a sign-in this
//! app started: the link `moonreel://auth/…` can be opened by any program or page.

use std::collections::HashMap;
use std::sync::Mutex;

use moonreel_storage::TrackerKind;

use crate::{LoginPayload, LoginStart, TrackerError};

/// How long an answer is waited for, in seconds.
const LIFETIME_S: i64 = 600;

struct Pending {
    state: String,
    code_verifier: Option<String>,
    started_at: i64,
}

/// One pending sign-in for each tracker. Starting another replaces it.
#[derive(Default)]
pub struct PendingLogins {
    started: Mutex<HashMap<TrackerKind, Pending>>,
}

impl PendingLogins {
    pub fn begin(&self, login: &LoginStart, now: i64) {
        self.lock().insert(
            login.tracker,
            Pending {
                state: login.state.clone(),
                code_verifier: login.code_verifier.clone(),
                started_at: now,
            },
        );
    }

    /// The payload to finish the sign-in of `tracker` with: it carries the code verifier
    /// that was kept here. The pending sign-in is used up by this.
    ///
    /// An answer that names a `state` must name the one that was sent. One without a `state`
    /// was typed in by hand and is taken while a sign-in is pending. Anything else is
    /// [`TrackerError::AuthStateMismatch`], and leaves the pending sign-in for its own answer.
    pub fn finish(
        &self,
        tracker: TrackerKind,
        payload: LoginPayload,
        now: i64,
    ) -> Result<LoginPayload, TrackerError> {
        let mut started = self.lock();
        let Some(pending) = started.get(&tracker) else {
            return Err(TrackerError::AuthStateMismatch);
        };
        if now.saturating_sub(pending.started_at) > LIFETIME_S {
            started.remove(&tracker);
            return Err(TrackerError::AuthStateMismatch);
        }
        let answered = match &payload {
            LoginPayload::Token { state, .. } | LoginPayload::Code { state, .. } => state,
        };
        if let Some(answered) = answered
            && !same(answered, &pending.state)
        {
            return Err(TrackerError::AuthStateMismatch);
        }
        let Some(pending) = started.remove(&tracker) else {
            return Err(TrackerError::AuthStateMismatch);
        };
        Ok(match payload {
            LoginPayload::Code {
                code,
                state,
                client_id,
                ..
            } => LoginPayload::Code {
                code,
                state,
                code_verifier: pending
                    .code_verifier
                    .ok_or(TrackerError::AuthStateMismatch)?,
                client_id,
            },
            token @ LoginPayload::Token { .. } => token,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<TrackerKind, Pending>> {
        self.started
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Whether two strings are equal, in a time that does not tell where they differ.
fn same(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0u8, |differences, (a, b)| differences | (a ^ b))
            == 0
}
