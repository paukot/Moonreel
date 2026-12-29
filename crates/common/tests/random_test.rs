// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::random::random_hex;

#[test]
fn random_hex_returns_expected_length_and_distinct_values() {
    let a = random_hex(32);
    let b = random_hex(32);
    assert_eq!(a.len(), 64);
    assert_eq!(b.len(), 64);
    assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(a, b);
}
