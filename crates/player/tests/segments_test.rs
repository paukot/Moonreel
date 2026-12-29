// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! The rules for skip segments (docs/05-player.md, Skip segments), as tables.

use moonreel_player::ChapterInfo;
use moonreel_player::segments::{
    SkipSegment, ends_the_file, from_chapters, holding, in_late_outro, is_skipped_by_itself,
    merge_with_chapters, offered, usable,
};
use moonreel_storage::settings::{Settings, SettingsDefaults};
use moonreel_storage::{SegmentKind, StoredSegment};

const DURATION: f64 = 1440.0;

fn known(kind: SegmentKind, start: f64, end: f64, episode_length: f64) -> StoredSegment {
    StoredSegment {
        kind,
        start,
        end,
        episode_length,
    }
}

fn segment(kind: SegmentKind, start: f64, end: f64) -> SkipSegment {
    SkipSegment { kind, start, end }
}

#[test]
fn what_is_known_is_fitted_to_the_file() {
    use SegmentKind::Op;
    // What is known as (start, end, length it was taken from), and where it is in this file.
    let table = [
        ("of this cut", (90.0, 180.0, DURATION), Some((90.0, 180.0))),
        (
            "five seconds off is the same cut",
            (90.0, 180.0, 1435.0),
            Some((90.0, 180.0)),
        ),
        (
            "a longer file shifts it later",
            (90.0, 180.0, 1434.0),
            Some((96.0, 186.0)),
        ),
        (
            "a shorter file shifts it earlier",
            (90.0, 180.0, 1460.0),
            Some((70.0, 160.0)),
        ),
        (
            "just under half a minute still shifts",
            (90.0, 180.0, 1411.0),
            Some((119.0, 209.0)),
        ),
        ("half a minute is another cut", (90.0, 180.0, 1410.0), None),
        (
            "so is half a minute the other way",
            (90.0, 180.0, 1470.0),
            None,
        ),
        ("shorter than five seconds", (100.0, 104.9, DURATION), None),
        (
            "five seconds",
            (100.0, 105.0, DURATION),
            Some((100.0, 105.0)),
        ),
        (
            "starts at the end of the file",
            (1440.0, 1500.0, DURATION),
            None,
        ),
        ("starts beyond it", (1500.0, 1560.0, DURATION), None),
        (
            "ends beyond it",
            (1400.0, 1500.0, DURATION),
            Some((1400.0, 1440.0)),
        ),
        (
            "too little of it is in the file",
            (1437.0, 1500.0, DURATION),
            None,
        ),
        (
            "shifted to before the start",
            (2.0, 92.0, 1450.0),
            Some((0.0, 82.0)),
        ),
        ("shifted past the end", (1430.0, 1440.0, 1420.0), None),
        (
            "a length that nobody measured",
            (90.0, 180.0, 0.0),
            Some((90.0, 180.0)),
        ),
    ];
    for (name, (start, end, length), expected) in table {
        let fitted = usable(&[known(Op, start, end, length)], Some(DURATION));
        let expected: Vec<_> = expected
            .map(|(start, end)| segment(Op, start, end))
            .into_iter()
            .collect();
        assert_eq!(fitted, expected, "{name}");
    }
}

#[test]
fn without_the_length_of_the_file_nothing_is_skipped() {
    let all = [known(SegmentKind::Op, 90.0, 180.0, DURATION)];
    for duration in [None, Some(0.0), Some(f64::NAN), Some(f64::INFINITY)] {
        assert_eq!(usable(&all, duration), [], "{duration:?}");
    }
}

#[test]
fn they_are_in_the_order_of_the_file() {
    let all = [
        known(SegmentKind::Ed, 1300.0, 1390.0, DURATION),
        known(SegmentKind::Recap, 0.0, 30.0, DURATION),
        known(SegmentKind::Op, 30.0, 120.0, DURATION),
    ];
    let kinds: Vec<_> = usable(&all, Some(DURATION))
        .iter()
        .map(|segment| segment.kind)
        .collect();
    assert_eq!(
        kinds,
        [SegmentKind::Recap, SegmentKind::Op, SegmentKind::Ed]
    );
}

#[test]
fn it_is_offered_from_its_start_until_a_second_before_its_end() {
    let op = segment(SegmentKind::Op, 90.0, 180.0);
    let next = segment(SegmentKind::Recap, 180.0, 210.0);
    let both = [op, next];
    for (position, expected) in [
        (89.9, None),
        (90.0, Some(op)),
        (178.9, Some(op)),
        (179.0, None),
        (179.9, None),
        // Where the one ends the other begins.
        (180.0, Some(next)),
        (209.0, None),
    ] {
        assert_eq!(offered(&both, position), expected, "at {position}");
    }
}

#[test]
fn all_that_overlap_hold_a_position_and_the_first_of_them_is_offered() {
    let recap = segment(SegmentKind::Recap, 0.0, 100.0);
    let op = segment(SegmentKind::Op, 30.0, 90.0);
    let both = [recap, op];
    for (position, expected) in [
        (10.0, vec![recap]),
        (30.0, vec![recap, op]),
        (89.0, vec![recap]),
        (99.0, vec![]),
    ] {
        assert_eq!(
            holding(&both, position).collect::<Vec<_>>(),
            expected,
            "at {position}"
        );
        assert_eq!(
            offered(&both, position),
            expected.first().copied(),
            "at {position}"
        );
    }
}

#[test]
fn only_an_outro_that_reaches_the_end_is_the_end() {
    use SegmentKind::{Ed, MixedEd, MixedOp, Op, Recap};
    for (kind, end, expected) in [
        (Ed, 1440.0, true),
        (Ed, 1435.0, true),
        (MixedEd, 1436.0, true),
        (Ed, 1434.9, false),
        (Op, 1440.0, false),
        (MixedOp, 1440.0, false),
        (Recap, 1440.0, false),
    ] {
        let one = segment(kind, 1300.0, end);
        assert_eq!(
            ends_the_file(one, Some(DURATION)),
            expected,
            "{kind:?} to {end}"
        );
        assert!(!ends_the_file(one, None));
    }
}

#[test]
fn reaching_a_late_outro_counts() {
    use SegmentKind::{Ed, MixedEd, Op};
    for (kind, start, position, expected) in [
        (Ed, 1100.0, 1100.0, true),
        (MixedEd, 1100.0, 1400.0, true),
        (Ed, 1100.0, 1099.9, false),
        // One that begins before 70 % says nothing about having watched.
        (Ed, 1008.0, 1200.0, false),
        (Ed, 1008.1, 1200.0, true),
        (Op, 1100.0, 1200.0, false),
    ] {
        let all = [segment(kind, start, start + 90.0)];
        let counts = in_late_outro(&all, position, Some(DURATION));
        assert_eq!(counts, expected, "{kind:?} at {start}, position {position}");
        assert!(!in_late_outro(&all, position, None));
    }
}

#[test]
fn each_kind_follows_its_own_setting() {
    use SegmentKind::{Ed, MixedEd, MixedOp, Op, Recap};
    let defaults = SettingsDefaults {
        downloads_folder: "videos".into(),
        pre_release: true,
    };
    let mut settings = Settings::defaults(&defaults);
    let all = [Op, MixedOp, Ed, MixedEd, Recap];
    let skipped = |settings: &Settings| all.map(|kind| is_skipped_by_itself(kind, settings));
    assert_eq!(skipped(&settings), [false; 5]);
    settings.auto_skip_intro = true;
    assert_eq!(skipped(&settings), [true, true, false, false, false]);
    settings.auto_skip_intro = false;
    settings.auto_skip_outro = true;
    assert_eq!(skipped(&settings), [false, false, true, true, false]);
    settings.auto_skip_outro = false;
    settings.auto_skip_recap = true;
    assert_eq!(skipped(&settings), [false, false, false, false, true]);
}

#[test]
fn derives_skip_segments_from_mkv_chapters_and_prefers_them_over_online() {
    let chapters = vec![
        ChapterInfo {
            index: 0,
            title: "Prologue".into(),
            time: 0.0,
        },
        ChapterInfo {
            index: 1,
            title: "OP".into(),
            time: 75.0,
        },
        ChapterInfo {
            index: 2,
            title: "Part A".into(),
            time: 165.0,
        },
        ChapterInfo {
            index: 3,
            title: "Ending Credits".into(),
            time: 1320.0,
        },
        ChapterInfo {
            index: 4,
            title: "Preview".into(),
            time: 1410.0,
        },
    ];
    let local = from_chapters(&chapters, Some(DURATION));
    assert_eq!(
        local,
        vec![
            segment(SegmentKind::Op, 75.0, 165.0),
            segment(SegmentKind::Ed, 1320.0, 1410.0),
        ]
    );

    // Online AniSkip has a shifted OP and a Recap; local OP wins while online Recap fills in.
    let online = vec![
        segment(SegmentKind::Recap, 10.0, 50.0),
        segment(SegmentKind::Op, 80.0, 170.0),
    ];
    let merged = merge_with_chapters(local, online);
    assert_eq!(
        merged,
        vec![
            segment(SegmentKind::Recap, 10.0, 50.0),
            segment(SegmentKind::Op, 75.0, 165.0),
            segment(SegmentKind::Ed, 1320.0, 1410.0),
        ]
    );

    // A mislabeled 15-minute chapter is ignored so it is never treated as a skippable intro.
    let too_long = vec![ChapterInfo {
        index: 0,
        title: "Opening".into(),
        time: 0.0,
    }];
    assert_eq!(from_chapters(&too_long, Some(DURATION)), vec![]);
}
