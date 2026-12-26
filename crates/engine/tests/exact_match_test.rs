// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::{SourceRef, SourceRefKind, SourceShow};
use moonreel_engine::exact_match::exact_matches;

fn show(title: &str) -> SourceShow {
    SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge { token: "1".into() },
        },
        title: title.into(),
        anilist_id: None,
        local_id: None,
        mal_id: None,
    }
}

#[test]
fn case_and_spacing_do_not_matter_and_everything_else_does() {
    let shows = [
        "Big Show",
        " BIG \t show ",
        "Big Show 2",
        "The Big Show",
        "Big-Show",
    ]
    .map(show);

    let kept = exact_matches("  big   SHOW ", shows.to_vec());

    let titles: Vec<_> = kept.iter().map(|show| show.title.as_str()).collect();
    assert_eq!(titles, ["Big Show", " BIG \t show "]);
}
