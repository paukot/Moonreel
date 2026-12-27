// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::{Duration, Instant};

use super::load_again;

#[test]
fn a_page_that_dies_again_at_once_is_left_alone() {
    let first = Instant::now();
    assert!(load_again(None, first));
    for (later, again) in [(1, false), (29, false), (30, true), (3600, true)] {
        let now = first + Duration::from_secs(later);
        assert_eq!(load_again(Some(first), now), again, "{later} s later");
    }
}
