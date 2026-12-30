// SPDX-License-Identifier: GPL-3.0-or-later

//! When a change of the watchlist goes to a tracker (docs/08-metadata-and-trackers.md, Sync).

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// A change waits this long, so that the next few of the same show go with it.
pub const HOLD_S: i64 = 10;

const FIRST_WAITS: [i64; 4] = [MINUTE, 5 * MINUTE, 30 * MINUTE, 2 * HOUR];
const DAILY_TRIES: usize = 7;

/// When a change that failed for the `attempts`th time is tried again. None once it is given up.
pub fn retry_at(attempts: u32, now: i64) -> Option<i64> {
    let failed = usize::try_from(attempts).ok()?.checked_sub(1)?;
    let wait = match FIRST_WAITS.get(failed) {
        Some(wait) => *wait,
        None if failed < FIRST_WAITS.len() + DAILY_TRIES => DAY,
        None => return None,
    };
    Some(now + wait)
}
