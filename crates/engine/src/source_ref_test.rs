// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Duration;

use moonreel_common::ids::{AnilistId, SourceRef, SourceRefKind, SourceShow};

use super::{Lookups, pick};

fn show(token: &str, id: Option<u32>, title: &str) -> SourceShow {
    SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge {
                token: token.into(),
            },
        },
        title: title.into(),
        anilist_id: id.map(AnilistId),
        local_id: None,
        mal_id: None,
    }
}

#[test]
fn picks_a_show_by_its_id_or_by_a_title_only_it_has() {
    let shows = vec![
        show("a", Some(1), "Same"),
        show("b", Some(2), "Same"),
        show("c", None, "Some  TITLE"),
        show("d", None, "Twice"),
        show("e", None, "Twice"),
        show("f", Some(3), "Known"),
    ];
    for (id, title, expected) in [
        (Some(2), "Another title", Some("b")),
        (Some(9), "some title", Some("c")),
        (None, "some title", Some("c")),
        (None, "known", Some("f")),
        // Two of them, or one that is known to be another show.
        (None, "same", None),
        (None, "twice", None),
        (Some(9), "known", None),
        (Some(9), "some", None),
    ] {
        let found = pick(shows.clone(), id.map(AnilistId), title);
        let expected = expected.map(|token| SourceRefKind::Bridge {
            token: token.into(),
        });
        assert_eq!(
            found.map(|show| show.source_ref.kind),
            expected,
            "{id:?} {title}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_show_is_searched_three_times_an_hour() {
    let lookups = Lookups::default();
    let minutes = |minutes: u64| Duration::from_secs(minutes * 60);
    for _ in 0..3 {
        assert!(lookups.allow("1"));
        tokio::time::advance(minutes(10)).await;
    }
    assert!(!lookups.allow("1"));
    assert!(lookups.allow("2"));

    // The first of the three is an hour old now. A refused one did not count.
    tokio::time::advance(minutes(30)).await;
    assert!(lookups.allow("1"));
    assert!(!lookups.allow("1"));
    lookups.give_back("1");
    assert!(lookups.allow("1"));
}
