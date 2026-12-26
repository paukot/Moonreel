// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::SourceShow;

/// Keeps the shows whose title is the query, as ani-cli's exact-match option does
/// (docs/04-engine-ani-cli.md, Exact match). In fallback mode the result index counts the
/// unfiltered list, so this comes after everything that stores an index.
pub fn exact_matches(query: &str, mut shows: Vec<SourceShow>) -> Vec<SourceShow> {
    let wanted = normalise(query);
    shows.retain(|show| normalise(&show.title) == wanted);
    shows
}

pub(crate) fn normalise(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().map(str::to_lowercase).collect();
    words.join(" ")
}
