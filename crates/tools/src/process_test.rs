// SPDX-License-Identifier: GPL-3.0-or-later

use super::{TRIES, until_none_is_left};

/// How often it sends when a member is there to take the signal the first `times` times.
async fn sends(times: u32) -> u32 {
    let mut sent = 0;
    until_none_is_left(|| {
        sent += 1;
        sent <= times
    })
    .await;
    sent
}

#[tokio::test(start_paused = true)]
async fn a_group_is_signalled_until_no_member_is_left_and_not_for_ever() {
    // Nothing is left: one send says so.
    assert_eq!(sends(0).await, 1);
    // A member that the first signals did not reach.
    assert_eq!(sends(3).await, 4);
    // One that stays, such as a process that nothing reaps.
    assert_eq!(sends(u32::MAX).await, TRIES);
}
