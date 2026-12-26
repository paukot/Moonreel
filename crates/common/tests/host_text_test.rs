// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::host_text::fill;

#[test]
fn placeholders_get_their_values_once() {
    let values = [("episode", "{{seconds}}"), ("seconds", "7")];
    for (text, expected) in [
        (
            "Episode {{episode}} in {{ seconds }} s",
            "Episode {{seconds}} in 7 s",
        ),
        ("{{seconds}}{{seconds}}", "77"),
        ("{{unknown}} stays", "{{unknown}} stays"),
        ("open {{seconds", "open {{seconds"),
        ("${seconds} {seconds}", "${seconds} {seconds}"),
    ] {
        assert_eq!(fill(text, &values), expected);
    }
}
