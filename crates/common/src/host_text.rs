// SPDX-License-Identifier: GPL-3.0-or-later

//! The translated texts that Rust shows by itself, outside the page
//! (docs/14-i18n-and-accessibility.md, Strings used outside the page).

/// Puts `values` in the place of their `{{name}}`. A name without a value stays as it is, and
/// what a value holds is never looked at again.
pub fn fill(text: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("{{") {
        filled.push_str(before);
        let Some((name, after)) = after.split_once("}}") else {
            filled.push_str("{{");
            rest = after;
            continue;
        };
        match values.iter().find(|(known, _)| *known == name.trim()) {
            Some((_, value)) => filled.push_str(value),
            None => filled.extend(["{{", name, "}}"]),
        }
        rest = after;
    }
    filled.push_str(rest);
    filled
}
