// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use moonreel_downloads::progress::{
    FfmpegBlocks, Meter, Progress, Reading, TEMPLATE, fragments_named, parse_ytdlp,
};
use tokio::time::advance;

#[test]
fn a_line_of_yt_dlp_is_read_by_its_mark() {
    let line = "MRDL|downloading|1024|NA|4096.5|2048.75|3|5|20";
    let expected = Reading {
        received: Some(1024),
        estimate: Some(4096),
        speed_bps: Some(2048),
        eta_seconds: Some(3),
        fragments_done: Some(5),
        fragments_total: Some(20),
        ..Reading::default()
    };
    assert_eq!(parse_ytdlp(line), Some(expected));
    assert_eq!(parse_ytdlp("[download] 12.5% of 3MiB"), None);
    // As many fields as the parser reads.
    assert_eq!(TEMPLATE.matches('|').count(), line.matches('|').count());
}

#[test]
fn nonsense_is_the_same_as_nothing() {
    let nothing = Some(Reading::default());
    for line in [
        "MRDL|",
        "MRDL|downloading|NA|NA|NA|NA|NA|NA|NA",
        "MRDL|téléchargement|-1|1,5|NaN|inf|12:30||0",
        "MRDL|x|\u{fffd}|1e999|-0.5|None|--|1.2.3|0|more|fields",
    ] {
        assert_eq!(parse_ytdlp(line), nothing, "{line}");
    }
    let huge = parse_ytdlp("MRDL|x|1e300|||||1e300|1e300").unwrap();
    assert_eq!(huge.received, Some(u64::MAX));
    assert_eq!(huge.fragments_total, None);
}

#[test]
fn the_number_of_fragments_comes_before_the_first_report() {
    let cases = [
        ("[hlsnative] Total fragments: 150", Some(150)),
        (
            "[hlsnative] Total fragments: 150 (not including 2 ad)",
            Some(150),
        ),
        ("[hlsnative] Total fragments: unknown (live)", None),
        ("[hlsnative] Total fragments: 0", None),
        ("ERROR: [x] Total fragments: 150", None),
    ];
    for (line, expected) in cases {
        assert_eq!(fragments_named(line), expected, "{line}");
    }
}

fn blocks(text: &str) -> Vec<Reading> {
    let mut blocks = FfmpegBlocks::default();
    text.lines().filter_map(|line| blocks.take(line)).collect()
}

#[test]
fn ffmpeg_reports_come_in_blocks() {
    let text = "frame=0\nout_time_us=N/A\ntotal_size=N/A\nspeed=N/A\nprogress=continue\n\
        [https @ 0x1] Opening\ntotal_size=4096\nout_time_us=2500000\nspeed= 1.5x\nprogress=end\n\
        total_size=9";
    let last = Reading {
        received: Some(4096),
        seconds: Some(2.5),
        pace: Some(1.5),
        ..Reading::default()
    };
    assert_eq!(blocks(text), [Reading::default(), last]);
}

async fn take(meter: &mut Meter, reading: Reading) -> (bool, Progress) {
    advance(Duration::from_secs(1)).await;
    let step = meter.take(&reading);
    (step.moved, step.report.unwrap())
}

#[tokio::test(start_paused = true)]
async fn progress_never_goes_back_or_past_the_end() {
    let mut meter = Meter::new(None);
    let fragments = |done, total, received, estimate| Reading {
        received: Some(received),
        estimate: Some(estimate),
        fragments_done: Some(done),
        fragments_total: Some(total),
        ..Reading::default()
    };
    let (moved, first) = take(&mut meter, fragments(5, 10, 500, 1000)).await;
    assert!(moved);
    assert_eq!(first.fraction, Some(0.5));

    // A fragment that is begun again, and an estimate that shrinks below what is there.
    let (moved, second) = take(&mut meter, fragments(4, 10, 400, 100)).await;
    assert!(!moved);
    assert_eq!((second.received, second.total), (500, Some(500)));
    assert_eq!(second.fraction, Some(0.5));

    let (_, last) = take(&mut meter, fragments(12, 10, 600, 100)).await;
    assert_eq!((last.fraction, last.fragments_done), (Some(1.0), Some(10)));
}

#[tokio::test(start_paused = true)]
async fn the_length_of_the_episode_tells_how_far_ffmpeg_is() {
    let reading = |seconds, received| Reading {
        received: Some(received),
        seconds: Some(seconds),
        pace: Some(2.0),
        ..Reading::default()
    };
    let mut meter = Meter::new(Some(100.0));
    take(&mut meter, reading(0.0, 0)).await;
    let (_, now) = take(&mut meter, reading(20.0, 1000)).await;
    assert_eq!(now.fraction, Some(0.2));
    assert_eq!((now.eta_seconds, now.speed_bps), (Some(40), Some(1000)));

    let mut unknown = Meter::new(None);
    let (_, now) = take(&mut unknown, reading(20.0, 1000)).await;
    assert_eq!((now.fraction, now.eta_seconds), (None, None));
}

#[tokio::test(start_paused = true)]
async fn reports_that_come_too_fast_are_counted_but_not_passed_on() {
    let mut meter = Meter::new(None);
    let reading = |received| Reading {
        received: Some(received),
        ..Reading::default()
    };
    assert!(meter.take(&reading(1)).report.is_some());
    let step = meter.take(&reading(2));
    assert!(step.moved && step.report.is_none());
    advance(Duration::from_millis(250)).await;
    let step = meter.take(&reading(2));
    assert!(!step.moved);
    assert_eq!(step.report.unwrap().received, 2);
}
