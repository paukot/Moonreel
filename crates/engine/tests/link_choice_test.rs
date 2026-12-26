// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{QualityPref, StreamLink};
use moonreel_engine::link_choice::{choose, only_web, qualities, sort};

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

#[test]
fn only_addresses_of_the_web_are_kept() {
    let bad = [
        "file:///etc/passwd",
        "/etc/passwd",
        "edl://a,b",
        "ytdl://x",
        "httpx://example.invalid/",
        " https://example.invalid/",
        "https:/example.invalid/",
        "",
    ];
    for address in bad {
        let mut list = links(&["1080p a", "720p b", "480p c+"]);
        list[0].url = address.into();
        list[1].audio_url = Some(address.into());
        list[2].subtitle_url = Some(address.into());
        only_web(&mut list);
        assert_eq!(qualities(&list), ["480p"], "{address}");
        assert_eq!(list[0].subtitle_url, None, "{address}");
    }

    let mut list = links(&["1080p a+", "720p b"]);
    list[1].url = "HTTP://example.invalid/clip.mp4".into();
    list[1].audio_url = Some("https://example.invalid/audio.m3u8".into());
    let kept = list.clone();
    only_web(&mut list);
    assert_eq!(list, kept);
}
