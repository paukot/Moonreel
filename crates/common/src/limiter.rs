// SPDX-License-Identifier: GPL-3.0-or-later

//! How fast one service is asked (docs/08-metadata-and-trackers.md, Rate limit). All AniList
//! traffic, catalog and tracker, shares one limiter. Written by hand: it needs two priorities
//! and a full stop besides a quota.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::Notify;
use tokio::time::{Instant, sleep_until};

use crate::http::{Response, StatusCode, header};

/// AniList: 20 requests a minute, so one every three seconds.
const ANILIST_EARNS_ONE_IN: Duration = Duration::from_secs(3);
const BURST: u32 = 5;
/// What a 429 without `Retry-After` stands for.
const DEFAULT_WAIT: Duration = Duration::from_secs(60);
const LONGEST_WAIT: Duration = Duration::from_secs(3600);
/// With this many requests left or fewer, the service is left alone for a minute: the longest
/// AniList's window can still run.
const FEW_LEFT: u32 = 3;
const PAUSE_WHEN_FEW_ARE_LEFT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// For what the user is looking at. Goes before every background request.
    Visible,
    Background,
}

#[derive(Debug, Clone)]
pub struct Limiter(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    /// How long it takes until one more request may go out.
    earns_one_in: Duration,
    state: Mutex<State>,
    /// Told when something changed that a waiting request cannot work out from the clock.
    changed: Notify,
}

#[derive(Debug)]
struct State {
    /// When the bucket is full again. Each request moves it `earns_one_in` further.
    full_at: Instant,
    stopped_until: Instant,
    visible_waiting: u32,
}

/// The pace for AniList.
impl Default for Limiter {
    fn default() -> Self {
        Self::one_every(ANILIST_EARNS_ONE_IN)
    }
}

impl Limiter {
    /// Five at once, and then one in every `earns_one_in`.
    pub fn one_every(earns_one_in: Duration) -> Self {
        let now = Instant::now();
        Self(Arc::new(Shared {
            earns_one_in,
            state: Mutex::new(State {
                full_at: now,
                stopped_until: now,
                visible_waiting: 0,
            }),
            changed: Notify::new(),
        }))
    }

    /// Returns when one request may be sent. Dropping the future gives up the place. As soon as
    /// it is clear that nothing goes out before `deadline`, it fails with how long that lasts.
    pub async fn acquire(
        &self,
        priority: Priority,
        deadline: Option<Instant>,
    ) -> Result<(), Duration> {
        let _waiting = (priority == Priority::Visible).then(|| Waiting::new(self));
        loop {
            // Registered before the state is read, so that no change between the two is lost.
            let changed = self.0.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            let until = {
                let mut state = self.state();
                let now = Instant::now();
                if state.stopped_until > now {
                    if deadline.is_some_and(|deadline| state.stopped_until > deadline) {
                        return Err(state.stopped_until - now);
                    }
                    Some(state.stopped_until)
                } else if priority == Priority::Background && state.visible_waiting > 0 {
                    None
                } else {
                    let full_at = state.full_at.max(now) + self.0.earns_one_in;
                    // The earliest time at which one of the burst is free.
                    let free_at = full_at - self.0.earns_one_in * BURST;
                    if free_at <= now {
                        state.full_at = full_at;
                        return Ok(());
                    }
                    Some(free_at)
                }
            };
            match until {
                Some(until) => tokio::select! {
                    () = sleep_until(until) => {}
                    () = changed => {}
                },
                None => changed.await,
            }
        }
    }

    /// Does what an answer says about the requests that follow. For a 429, how long nothing goes
    /// out: the request may be sent once more after that.
    pub fn heed(&self, response: &Response) -> Option<Duration> {
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            let wait = number(response, header::RETRY_AFTER.as_str())
                .map_or(DEFAULT_WAIT, |seconds| Duration::from_secs(seconds.into()))
                .min(LONGEST_WAIT);
            self.stop_for(wait);
            return Some(wait);
        }
        if number(response, "x-ratelimit-remaining").is_some_and(|left| left <= FEW_LEFT) {
            self.stop_for(PAUSE_WHEN_FEW_ARE_LEFT);
        }
        None
    }

    /// No request goes out for `wait`: after a 429, or when AniList says that little is left.
    pub fn stop_for(&self, wait: Duration) {
        let mut state = self.state();
        state.stopped_until = state.stopped_until.max(Instant::now() + wait);
        drop(state);
        self.0.changed.notify_waiters();
    }

    /// How long no request goes out. Zero when nothing stops them.
    pub fn held_for(&self) -> Duration {
        let stopped_until = self.state().stopped_until;
        stopped_until.saturating_duration_since(Instant::now())
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn number(response: &Response, name: &str) -> Option<u32> {
    response.headers().get(name)?.to_str().ok()?.parse().ok()
}

/// Counts a visible request for as long as it waits, also one that is given up.
struct Waiting<'a>(&'a Limiter);

impl<'a> Waiting<'a> {
    fn new(limiter: &'a Limiter) -> Self {
        limiter.state().visible_waiting += 1;
        Self(limiter)
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.state().visible_waiting -= 1;
        self.0.0.changed.notify_waiters();
    }
}
