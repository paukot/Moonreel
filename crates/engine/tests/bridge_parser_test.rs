// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{AnilistId, EpisodeNumber, SourceRefKind};
use moonreel_engine::ModeScope;
use moonreel_engine::bridge_parser::{ParseError, episodes, links, search, selftest};

fn answer(operation: &str, records: &[&str]) -> String {
    let mut text = format!("MRB\t1\t{operation}\t5.2.4\n");
    for record in records {
        text.push_str(record);
        text.push('\n');
    }
    text + &format!("END\t{}\n", records.len())
}

#[test]
fn reads_the_selftest() {
    let text = answer("selftest", &["OK\tmade-up\tall", "UA\tFake/1.0 (made up)"]);
    let result = selftest(&text).unwrap();
    assert_eq!(result.ani_cli_version, "5.2.4");
    assert_eq!(result.provider, "made-up");
    assert_eq!(result.mode_scope, ModeScope::All);
    assert_eq!(result.user_agent, "Fake/1.0 (made up)");

    let without_agent = answer("selftest", &["OK\tmade-up\tlinks"]);
    assert!(selftest(&without_agent).is_err());
}

#[test]
fn keeps_empty_fields_in_their_place() {
    let text = answer(
        "search",
        &["R\t22:s2:\t22\t\tBig Show: \"The Movie\" (2nd)"],
    );
    let shows = search(&text, "made-up").unwrap();
    assert_eq!(shows[0].anilist_id, Some(AnilistId(22)));
    assert_eq!(shows[0].mal_id, None);
    assert_eq!(shows[0].title, "Big Show: \"The Movie\" (2nd)");
    assert_eq!(shows[0].source_ref.provider, "made-up");
    let token = "22:s2:".to_owned();
    assert_eq!(shows[0].source_ref.kind, SourceRefKind::Bridge { token });

    let text = answer(
        "links",
        &["L\tdefault\tA B\thttps://example.invalid/a|b>c\t\t\t0\t\t"],
    );
    let link = &links(&text).unwrap()[0];
    assert_eq!(link.url, "https://example.invalid/a|b>c");
    assert_eq!(link.server, "A B");
    assert!(!link.hls);
    assert_eq!((&link.referer, &link.origin), (&None, &None));
    assert_eq!((&link.audio_url, &link.subtitle_url), (&None, &None));
}

#[test]
fn episode_numbers_stay_text() {
    let text = answer("episodes", &["E\t1", "E\t2.5", "E\t10"]);
    let expected = ["1", "2.5", "10"].map(|number| EpisodeNumber(number.into()));
    assert_eq!(episodes(&text).unwrap(), expected);
}

#[test]
fn an_empty_answer_is_an_answer() {
    assert_eq!(search(&answer("search", &[]), "made-up"), Ok(vec![]));
}

#[test]
fn windows_line_ends_change_nothing() {
    let text = answer("episodes", &["E\t1", "E\t2"]);
    assert_eq!(episodes(&text.replace('\n', "\r\n")), episodes(&text));
}

#[test]
fn chatter_is_ignored_wherever_it_stands() {
    let chatter = "\u{1b}[1;34mFetching page 2 of 3...\u{1b}[0m\nENDING\t7\nX\ty\n";
    let text =
        format!("{chatter}MRB\t1\tepisodes\t5.2.4\n{chatter}E\t1\n{chatter}END\t1\n{chatter}");
    assert_eq!(episodes(&text).unwrap().len(), 1);

    let noise = "x".repeat(1024) + "\n";
    let text = format!(
        "MRB\t1\tepisodes\t5.2.4\n{}E\t1\nEND\t1\n",
        noise.repeat(2048)
    );
    assert_eq!(episodes(&text).unwrap().len(), 1);
}

#[test]
fn a_damaged_answer_is_refused() {
    let table = [
        ("", ParseError::NoHeader),
        ("E\t1\nEND\t1\n", ParseError::NoHeader),
        (
            "MRB\t2\tepisodes\t5.2.4\nEND\t0\n",
            ParseError::WrongHeader("MRB\t2\tepisodes\t5.2.4".into()),
        ),
        (
            "MRB\t1\tsearch\t5.2.4\nEND\t0\n",
            ParseError::WrongHeader("MRB\t1\tsearch\t5.2.4".into()),
        ),
        ("MRB\t1\tepisodes\t5.2.4\nE\t1\n", ParseError::NoTrailer(1)),
        (
            "MRB\t1\tepisodes\t5.2.4\nE\t1\nEN",
            ParseError::NoTrailer(1),
        ),
        (
            "MRB\t1\tepisodes\t5.2.4\nE\t1\nEND\t2\n",
            ParseError::WrongCount {
                found: 1,
                announced: "2".into(),
            },
        ),
        (
            "MRB\t1\tepisodes\t5.2.4\nE\t1\nEND\n",
            ParseError::WrongCount {
                found: 1,
                announced: String::new(),
            },
        ),
        (
            "MRB\t1\tepisodes\t5.2.4\nE\t1\nE\t\nEND\t2\n",
            ParseError::BadRecord {
                number: 2,
                tag: "E".into(),
            },
        ),
    ];
    for (text, error) in table {
        assert_eq!(episodes(text), Err(error), "{text:?}");
    }
    // One field too few and one too many.
    for record in [
        "L\t720p\tA\thttps://example.invalid/a\t\t\t1\t",
        "L\t720p\tA\tu\t\t\t1\t\t\t",
    ] {
        assert!(links(&answer("links", &[record])).is_err(), "{record:?}");
    }
}
