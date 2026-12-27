// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Duration;

use moonreel_common::ids::EpisodeNumber;
use moonreel_player::rules::{
    backends_to_try, is_the_end, next, next_means_watched, previous, ran_long_enough,
    reaches_threshold, resume_at, run_around, start_within,
};
use moonreel_storage::settings::Backend;

#[test]
fn a_position_is_worth_resuming_after_30_s_and_before_the_threshold() {
    let rows = [
        (0.0, Some(100.0), 85, None),
        (30.0, Some(100.0), 85, None),
        (30.1, Some(100.0), 85, Some(30.1)),
        (84.9, Some(100.0), 85, Some(84.9)),
        (85.0, Some(100.0), 85, None),
        (84.9, Some(100.0), 50, None),
        // Without a length there is no threshold.
        (500.0, None, 85, Some(500.0)),
        (500.0, Some(0.0), 85, Some(500.0)),
    ];
    for (position, duration, threshold, expected) in rows {
        let result = resume_at(position, duration, threshold);
        assert_eq!(result, expected, "{position} of {duration:?}");
    }
}

#[test]
fn a_start_behind_the_end_is_the_beginning() {
    let rows = [
        (599.9, Some(600.0), 599.9),
        (600.0, Some(600.0), 0.0),
        (900.0, Some(600.0), 0.0),
        (900.0, None, 900.0),
        (900.0, Some(0.0), 900.0),
    ];
    for (start, length, expected) in rows {
        assert_eq!(
            start_within(start, length),
            expected,
            "{start} of {length:?}"
        );
    }
}

#[test]
fn watched_needs_a_known_length() {
    let rows = [
        (84.9, Some(100.0), 85, false),
        (85.0, Some(100.0), 85, true),
        (94.9, Some(100.0), 95, false),
        (50.0, Some(100.0), 50, true),
        (5000.0, None, 85, false),
        (0.0, Some(0.0), 85, false),
    ];
    for (position, duration, threshold, expected) in rows {
        let result = reaches_threshold(position, duration, threshold);
        assert_eq!(result, expected, "{position} of {duration:?}");
    }
}

#[test]
fn next_counts_as_watched_after_the_middle() {
    assert!(!next_means_watched(50.0, Some(100.0)));
    assert!(next_means_watched(50.1, Some(100.0)));
    assert!(!next_means_watched(50.1, None));
}

#[test]
fn the_list_says_what_comes_next() {
    let list = ["1", "2", "2.5", "4"].map(|number| EpisodeNumber(number.into()));
    let of = |number: &str| {
        let episode = EpisodeNumber(number.into());
        let text = |one: Option<&EpisodeNumber>| one.map(|one| one.0.clone());
        (text(previous(&list, &episode)), text(next(&list, &episode)))
    };
    let some = |number: &str| Some(number.to_owned());
    assert_eq!(of("1"), (None, some("2")));
    assert_eq!(of("2"), (some("1"), some("2.5")));
    assert_eq!(of("2.5"), (some("2"), some("4")));
    assert_eq!(of("4"), (some("2.5"), None));
    // It has gone from the list, or is written in another way.
    assert_eq!(of("3"), (None, None));
    assert_eq!(of("02"), (None, None));
}

#[test]
fn the_wanted_back_end_comes_first_and_the_others_in_a_fixed_order() {
    use Backend::{Custom, Embedded, Iina, Mpv, Vlc};
    let order = |wanted| backends_to_try(wanted).collect::<Vec<_>>();
    assert_eq!(order(Mpv), [Mpv, Embedded, Iina, Vlc]);
    assert_eq!(order(Embedded), [Embedded, Mpv, Iina, Vlc]);
    assert_eq!(order(Custom), [Custom, Embedded, Mpv, Iina, Vlc]);
}

#[test]
fn an_end_counts_only_near_the_end() {
    for (position, duration, expected) in [
        (1440.0, Some(1440.0), true),
        (1430.0, Some(1440.0), true),
        (1429.0, Some(1440.0), false),
        (700.0, Some(1440.0), false),
        // A clip: ten seconds would be too much of it.
        (57.0, Some(60.0), true),
        (56.0, Some(60.0), false),
        // Past the length the source promised.
        (61.0, Some(60.0), true),
        (1440.0, None, false),
        (0.0, Some(0.0), false),
    ] {
        assert_eq!(
            is_the_end(position, duration),
            expected,
            "{position} of {duration:?}"
        );
    }
}

#[test]
fn a_launched_player_has_to_run_for_seven_tenths_of_the_episode() {
    let cases = [
        (69, Some(100.0), false),
        (70, Some(100.0), true),
        // Nothing says how long it is: 24 minutes.
        (1007, None, false),
        (1008, None, true),
        // A length that cannot be one says nothing.
        (1007, Some(0.0), false),
        (1008, Some(-1.0), true),
        (0, Some(f64::NAN), false),
    ];
    for (seconds, length, counts) in cases {
        let ran = Duration::from_secs(seconds);
        assert_eq!(
            ran_long_enough(ran, length),
            counts,
            "{seconds} of {length:?}"
        );
    }
}

#[test]
fn downloaded_episodes_follow_each_other_only_without_a_gap() {
    let list = |text: &str| -> Vec<_> {
        let numbers = text.split_whitespace();
        numbers.map(|one| EpisodeNumber(one.into())).collect()
    };
    for (there, episode, run) in [
        ("1 2 3", "2", "1 2 3"),
        ("1 2 2.5 3", "2", "1 2 2.5 3"),
        ("2 2.5 4", "2", "2 2.5"),
        ("1 3 4 6", "4", "3 4"),
        ("0 1 5", "5", "5"),
        ("12 SP", "12", "12"),
        ("1 2", "7", ""),
    ] {
        let episode = EpisodeNumber(episode.into());
        assert_eq!(run_around(&list(there), &episode), list(run), "{there}");
    }
}
