// SPDX-License-Identifier: GPL-3.0-or-later

//! The sign-ins that were started and not finished yet, and their answers
//! (docs/08-metadata-and-trackers.md, Signing in). An answer is taken only for a sign-in this
//! app started: the link `moonreel://auth/…` can be opened by any program or page.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use moonreel_storage::TrackerKind;
use url::Url;

use crate::{LoginStart, TrackerError};

/// How long an answer is waited for, in seconds.
pub const LIFETIME_S: i64 = 600;

/// What came back from the browser, or was typed in by hand.
pub struct Answer {
    /// The token or the code. None when the user or the service said no.
    credential: Option<String>,
    /// The `state` it names. None when it was typed in.
    state: Option<String>,
}

impl Answer {
    /// Reads an address that the browser ended at, or the bare token or code.
    pub fn read(text: &str) -> Result<Self, TrackerError> {
        let text = text.trim();
        let url = Url::parse(text)
            .ok()
            .filter(|url| matches!(url.scheme(), "moonreel" | "http" | "https"));
        let Some(url) = url else {
            return Ok(Self {
                credential: Some(text.to_owned()),
                state: None,
            });
        };
        // AniList answers in the fragment, MyAnimeList in the query.
        let named: HashMap<String, String> = [url.query(), url.fragment()]
            .into_iter()
            .flatten()
            .flat_map(|part| url::form_urlencoded::parse(part.as_bytes()).into_owned())
            .collect();
        let credential = named.get("access_token").or_else(|| named.get("code"));
        if credential.is_none() && !named.contains_key("error") {
            return Err(TrackerError::AuthStateMismatch);
        }
        Ok(Self {
            credential: credential.cloned(),
            state: named.get("state").cloned(),
        })
    }
}

/// The tracker that a link `moonreel://auth/…` is of.
pub fn tracker_of_link(link: &str) -> Option<TrackerKind> {
    let url = Url::parse(link).ok()?;
    match (url.scheme(), url.host_str(), url.path()) {
        ("moonreel", Some("auth"), "/anilist") => Some(TrackerKind::Anilist),
        ("moonreel", Some("auth"), "/mal") => Some(TrackerKind::Mal),
        _ => None,
    }
}

/// One pending sign-in for each tracker, with the time it began. Starting another replaces it.
#[derive(Default)]
pub struct PendingLogins {
    started: Mutex<HashMap<TrackerKind, (LoginStart, i64)>>,
}

impl PendingLogins {
    pub fn begin(&self, login: LoginStart, now: i64) {
        self.lock().insert(login.tracker, (login, now));
    }

    /// The token or code of an answer, and the sign-in it is for, which is used up by this.
    ///
    /// An answer that names a `state` must name the one that was sent. One without a `state`
    /// was typed in by hand and is taken while a sign-in is pending: a link without one is not
    /// to be passed on to here. Anything else is [`TrackerError::AuthStateMismatch`], and leaves
    /// the pending sign-in for its own answer.
    pub fn finish(
        &self,
        tracker: TrackerKind,
        answer: Answer,
        now: i64,
    ) -> Result<(String, LoginStart), TrackerError> {
        let mut started = self.lock();
        let (login, began) = started
            .remove(&tracker)
            .ok_or(TrackerError::AuthStateMismatch)?;
        if now.saturating_sub(began) > LIFETIME_S {
            return Err(TrackerError::AuthStateMismatch);
        }
        if let Some(state) = &answer.state
            && !same(state, &login.details.state)
        {
            started.insert(tracker, (login, began));
            return Err(TrackerError::AuthStateMismatch);
        }
        let credential = answer.credential.ok_or(TrackerError::SignInRefused)?;
        Ok((credential, login))
    }

    /// The same for a link, which any program can open: it has to name its sign-in.
    pub fn finish_by_link(
        &self,
        tracker: TrackerKind,
        link: &str,
        now: i64,
    ) -> Result<(String, LoginStart), TrackerError> {
        let answer = Answer::read(link)?;
        if answer.state.is_none() {
            return Err(TrackerError::AuthStateMismatch);
        }
        self.finish(tracker, answer, now)
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<TrackerKind, (LoginStart, i64)>> {
        self.started.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whether two strings are equal, in a time that does not tell where they differ.
pub(crate) fn same(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0u8, |differences, (a, b)| differences | (a ^ b))
            == 0
}
