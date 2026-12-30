// SPDX-License-Identifier: GPL-3.0-or-later

//! What a service answered about an account, kept for a while, so that a page that is opened again
//! asks nobody (docs/08-metadata-and-trackers.md).

use moonreel_storage::{Database, TrackerKind, account_answers};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::TrackerError;

pub(crate) const HOUR_S: i64 = 60 * 60;

pub(crate) struct Kept {
    pub tracker: TrackerKind,
    pub database: Database,
    /// The time in Unix seconds.
    pub now: Box<dyn Fn() -> i64 + Send + Sync>,
}

impl Kept {
    pub fn key(&self, of: &str) -> String {
        format!("{}{of}", account_answers(self.tracker))
    }

    /// Who is signed in.
    pub async fn user(&self) -> Result<Option<String>, TrackerError> {
        let account = self.database.tracker_account_get(self.tracker);
        Ok(account.await?.map(|account| account.user_id))
    }

    /// What was answered within `lifetime` seconds, else what is answered now. When that cannot
    /// be had, the old answer is better than none.
    pub async fn or_ask<T: Serialize + DeserializeOwned>(
        &self,
        of: &str,
        lifetime: i64,
        ask: impl AsyncFnOnce() -> Result<T, TrackerError>,
    ) -> Result<T, TrackerError> {
        let key = self.key(of);
        let user = self.user().await?;
        let old: Option<(T, i64)> = self.database.answer(&key).await?;
        let now = (self.now)();
        match old {
            Some((old, at)) if (0..lifetime).contains(&(now - at)) => Ok(old),
            old => match ask().await {
                Ok(new) => {
                    // What was asked for one account must not stay for another.
                    if self.user().await? == user {
                        self.database.put_answer(&key, &new, now).await?;
                    }
                    Ok(new)
                }
                // Nobody is signed in any more.
                Err(error @ TrackerError::AuthExpired(_)) => Err(error),
                Err(error) => old.map(|(old, _)| old).ok_or(error),
            },
        }
    }

    /// Copies something of the account, unless that was done within `lifetime` seconds. Whether it
    /// was done now. `keep` stores what `ask` answered.
    pub async fn refresh<T>(
        &self,
        of: &str,
        lifetime: i64,
        ask: impl AsyncFnOnce() -> Result<T, TrackerError>,
        keep: impl AsyncFnOnce(T, i64) -> Result<(), TrackerError>,
    ) -> Result<bool, TrackerError> {
        let user = self.user().await?;
        if user.is_none() {
            return Ok(false);
        }
        let now = (self.now)();
        let last: Option<(serde_json::Value, i64)> = self.database.answer(&self.key(of)).await?;
        if last.is_some_and(|(_, at)| (0..lifetime).contains(&(now - at))) {
            return Ok(false);
        }
        let all = ask().await?;
        if self.user().await? != user {
            return Ok(false);
        }
        keep(all, now).await?;
        Ok(true)
    }
}
