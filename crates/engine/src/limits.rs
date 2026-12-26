// SPDX-License-Identifier: GPL-3.0-or-later

//! How often the source is asked (docs/04-engine-ani-cli.md, Timeouts and limits). One
//! [`Limits`] is shared by both engine modes.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::{Semaphore, SemaphorePermit};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::types::Operation;

const BETWEEN_STARTS: Duration = Duration::from_secs(1);

pub struct Limits {
    selftest: Semaphore,
    search: Semaphore,
    episodes: Semaphore,
    resolve: Semaphore,
    /// Locked while a start waits for its turn, so starts keep their order.
    last_start: tokio::sync::Mutex<Option<Instant>>,
    /// Belongs to the newest search.
    newest_search: Mutex<CancellationToken>,
}

/// The operation was cancelled, or replaced by a newer search, before it could start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancelled;

/// Allows one process start. Kept until the process has ended.
pub struct Permit<'a> {
    _slot: SemaphorePermit<'a>,
    /// Fires when the caller cancels, and for a search also when a newer one arrives.
    pub cancel: CancellationToken,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            selftest: Semaphore::new(1),
            search: Semaphore::new(1),
            episodes: Semaphore::new(2),
            resolve: Semaphore::new(2),
            last_start: tokio::sync::Mutex::default(),
            newest_search: Mutex::default(),
        }
    }
}

impl Limits {
    /// Waits until `operation` may start its process. A search replaces the one before it.
    pub async fn enter(
        &self,
        operation: Operation,
        cancel: &CancellationToken,
    ) -> Result<Permit<'_>, Cancelled> {
        let cancel = cancel.child_token();
        if operation == Operation::Search {
            self.replace_search(cancel.clone());
        }
        self.wait(operation, cancel).await
    }

    /// The same for a search the user did not type, such as finding a show again: it takes its
    /// turn, and it neither replaces another search nor is replaced by one.
    pub async fn enter_behind(
        &self,
        operation: Operation,
        cancel: &CancellationToken,
    ) -> Result<Permit<'_>, Cancelled> {
        self.wait(operation, cancel.child_token()).await
    }

    async fn wait(
        &self,
        operation: Operation,
        cancel: CancellationToken,
    ) -> Result<Permit<'_>, Cancelled> {
        let slots = match operation {
            Operation::Selftest => &self.selftest,
            Operation::Search => &self.search,
            Operation::Episodes => &self.episodes,
            Operation::Resolve => &self.resolve,
        };
        let turn = async {
            // Only a closed semaphore gives an error, and these are never closed.
            let slot = slots.acquire().await.map_err(|_| Cancelled)?;
            let mut last_start = self.last_start.lock().await;
            if let Some(last) = *last_start {
                tokio::time::sleep_until(last + BETWEEN_STARTS).await;
            }
            *last_start = Some(Instant::now());
            Ok(slot)
        };
        let slot = tokio::select! {
            biased;
            () = cancel.cancelled() => return Err(Cancelled),
            slot = turn => slot?,
        };
        Ok(Permit {
            _slot: slot,
            cancel,
        })
    }

    fn replace_search(&self, newest: CancellationToken) {
        let mut current = self
            .newest_search
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *current, newest).cancel();
    }
}
