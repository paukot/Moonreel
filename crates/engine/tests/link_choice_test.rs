// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{QualityPref, StreamLink};
use moonreel_engine::link_choice::{choose, qualities, sort};

/// "1080p a" or, with a subtitle, "1080p a+".
fn links(list: &[&str]) -> Vec<StreamLink> {
    let link = |text: &&str| {
        let (quality, server) = text.split_once(' ').unwrap();
        StreamLink {
            quality: quality.into(),
            server: server.trim_end_matches('+').into(),
            url: "https://example.invalid/1080.m3u8".into(),
            referer: None,
            origin: None,
            hls: true,
            audio_url: None,
            subtitle_url: server
                .ends_with('+')
                .then(|| "https://example.invalid/subs.vtt".into()),
        }
    };
    list.iter().map(link).collect()
}

#[test]
fn sorts_by_number_and_keeps_the_order_within_a_quality() {
    let mut list = links(&[
        "default a",
        "720p b",
        "1080p c",
        "480 d",
        "1080p e",
        "auto f",
    ]);
    sort(&mut list);
    let servers: Vec<_> = list.iter().map(|link| link.server.as_str()).collect();
    assert_eq!(servers, ["c", "e", "b", "d", "a", "f"]);
    assert_eq!(
        qualities(&list),
        ["1080p", "720p", "480", "default", "auto"]
    );
}

#[test]
fn each_preference_picks_its_link() {
    let full: &[&str] = &["2160p a+", "1080p b+", "720p c+", "360p d+", "default e+"];
    let table: &[(&[&str], QualityPref, &str, bool)] = &[
        (full, QualityPref::Best, "a", false),
        // Not "default", which has no number.
        (full, QualityPref::Worst, "d", false),
        (full, QualityPref::Height(1080), "b", false),
        (full, QualityPref::Height(720), "c", false),
        // Not there: the best, although "1080" stands in the address.
        (
            &["720p a+", "480p b+"],
            QualityPref::Height(1080),
            "a",
            true,
        ),
        (&["default a+"], QualityPref::Worst, "a", true),
        // The same quality with a subtitle comes first, another quality never does.
        (
            &["1080p a", "1080p b+", "720p c+"],
            QualityPref::Best,
            "b",
            false,
        ),
        (&["1080p a", "720p b+"], QualityPref::Best, "a", false),
        (&["720p a", "720p b+"], QualityPref::Height(1080), "b", true),
    ];
    for (list, wanted, server, fallback) in table {
        let list = links(list);
        let choice = choose(&list, *wanted).unwrap();
        assert_eq!(choice.link.server, *server, "{wanted:?}");
        assert_eq!(choice.quality_fallback, *fallback, "{wanted:?}");
    }
}

#[test]
fn nothing_can_be_chosen_from_nothing() {
    assert_eq!(choose(&[], QualityPref::Best), None);
}
