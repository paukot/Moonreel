// SPDX-License-Identifier: GPL-3.0-or-later

use super::{LONGEST_MESSAGE, log_line};

#[test]
fn a_message_stays_on_one_line() {
    assert_eq!(log_line("a\r\nb\nc"), "a\\nb\\nc");
}

#[test]
fn a_long_message_is_cut_between_characters() {
    let cut = log_line(&"é".repeat(LONGEST_MESSAGE));
    assert_eq!(cut.len(), LONGEST_MESSAGE);
}
