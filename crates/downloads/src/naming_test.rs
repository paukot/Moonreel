// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_storage::settings::template::Template;
use proptest::prelude::*;

use super::{ShowTitles, Subject, apart, key, path_of, with_quality};

const SHOW: AnilistId = AnilistId(154587);
const DEFAULT: &str = "{title}/{title} Episode {episode}.mp4";

fn named(template: &str, title: &str, episode: &str) -> String {
    let titles = ShowTitles {
        title: title.into(),
        ..ShowTitles::default()
    };
    of(template, &titles, episode)
}

fn of(template: &str, titles: &ShowTitles, episode: &str) -> String {
    let template = Template::parse(template).unwrap();
    let episode = EpisodeNumber(episode.into());
    path_of(
        &template,
        Subject {
            titles,
            show: SHOW,
            episode: &episode,
            mode: Mode::Dub,
        },
    )
}

#[test]
fn a_title_becomes_a_folder_and_a_file() {
    for (title, folder, file) in [
        (
            "Frieren: Beyond Journey's End",
            "Frieren_ Beyond Journey's End",
            "Frieren_ Beyond Journey's End Episode 8",
        ),
        ("CON", "CON_", "CON Episode 8"),
        ("nul.txt", "nul_.txt", "nul_.txt Episode 8"),
        ("COM¹", "COM¹_", "COM¹ Episode 8"),
        ("com10", "com10", "com10 Episode 8"),
        ("Yuru Yuri...", "Yuru Yuri", "Yuru Yuri... Episode 8"),
        (".hack//SIGN", "_hack__SIGN", "_hack__SIGN Episode 8"),
        ("..", "_", "_. Episode 8"),
        (
            "../../etc/passwd",
            "_._.._etc_passwd",
            "_._.._etc_passwd Episode 8",
        ),
        (
            "Fate/stay night",
            "Fate_stay night",
            "Fate_stay night Episode 8",
        ),
        ("A\0B\nC\tD", "A_B_C_D", "A_B_C_D Episode 8"),
        ("  A   B  ", "A B", "A B Episode 8"),
        (
            "Love 👩‍👩‍👧 Live ❤️",
            "Love 👩‍👩‍👧 Live ❤️",
            "Love 👩‍👩‍👧 Live ❤️ Episode 8",
        ),
        ("abc\u{202E}gnp.exe", "abcgnp.exe", "abcgnp.exe Episode 8"),
        ("Ga\u{308}ku", "G\u{e4}ku", "G\u{e4}ku Episode 8"),
        ("", "_", "Episode 8"),
        ("\u{200B}", "_", "Episode 8"),
        ("{episode}", "{episode}", "{episode} Episode 8"),
        ("<quality>", "_quality_", "_quality_ Episode 8"),
    ] {
        assert_eq!(
            named(DEFAULT, title, "8"),
            format!("{folder}/{file}.mp4"),
            "{title:?}"
        );
    }
}

#[test]
fn every_token_has_its_value() {
    let titles = ShowTitles {
        title: "T".into(),
        romaji: Some("R".into()),
        english: None,
        year: Some(2023),
    };
    for (template, episode, name) in [
        (
            "{title_romaji} {title_english} {episode}.mp4",
            "1",
            "R T 1.mp4",
        ),
        ("{episode:02}.mp4", "7", "07.mp4"),
        ("{episode:03}.mp4", "7.5", "007.5.mp4"),
        ("{episode:02}.mp4", "112", "112.mp4"),
        (
            "{mode} {year} {anilist_id} {episode}.mp4",
            "1",
            "dub 2023 154587 1.mp4",
        ),
        ("COM{episode}.mp4", "1", "COM1_.mp4"),
        ("a: b/{episode}.mp4", "1", "a_ b/1.mp4"),
    ] {
        assert_eq!(of(template, &titles, episode), name, "{template}");
    }
}

#[test]
fn what_is_not_known_takes_its_brackets_along() {
    assert_eq!(
        named("{title} ({year})/{episode} [{year}].mp4", "T", "1"),
        "T/1.mp4"
    );
    assert_eq!(named("{year}/{episode}.mp4", "T", "1"), "_/1.mp4");
}

#[test]
fn the_quality_is_put_in_at_the_end() {
    let open = named("{title} {quality}/{episode} ({quality}).mp4", "T", "1");
    for (quality, name) in [
        (Some("1080p"), "T 1080p/1 (1080p).mp4"),
        (Some("480"), "T 480p/1 (480p).mp4"),
        (Some("default"), "T/1.mp4"),
        (Some("a/b"), "T/1.mp4"),
        (None, "T/1.mp4"),
    ] {
        assert_eq!(with_quality(&open, quality), name, "{quality:?}");
    }
    // The folders before it are the user's and stay as they are.
    assert_eq!(
        with_quality("/v./CON/a <quality>.mp4", None),
        "/v./CON/a.mp4"
    );
}

#[test]
fn a_long_title_is_cut_and_the_episode_is_not() {
    let long = "転生したらスライムだった件".repeat(6);
    let path = named(DEFAULT, &long, "1100");
    let (folder, file) = path.split_once('/').unwrap();
    assert!(
        folder.len() <= 120 && folder.len() > 110,
        "{}",
        folder.len()
    );
    assert!(
        file.ends_with(" Episode 1100.mp4") && file.len() <= 100,
        "{file}"
    );

    let words = format!("{} {{episode}}.mp4", "w".repeat(300));
    assert!(named(&words, "T", "1100").ends_with("w1100.mp4"));
}

#[test]
fn a_cut_does_not_part_what_belongs_together() {
    // A family of three, 18 bytes. Whatever fits before it is there, or it is there whole.
    let family = "👩‍👩‍👧";
    for before in 0..20 {
        let title = format!("{}{}", "x".repeat(before), family.repeat(8));
        let path = named("{title}/{episode}.mp4", &title, "1");
        let folder = path.split_once('/').unwrap().0;
        let families = folder.trim_start_matches('x');
        assert_eq!(families.replace(family, ""), "", "{folder}");
    }
}

#[test]
fn a_taken_name_gets_what_tells_it_apart() {
    let other = AnilistId(5);
    let taken = [
        ("a.mp4", SHOW),
        ("b.mp4", other),
        ("c.mp4", other),
        ("c [154587].mp4", SHOW),
        ("d.mp4", SHOW),
        ("d (dub).mp4", other),
        ("e.mp4", other),
        ("e [154587].mp4", SHOW),
        ("e (dub) [154587].mp4", other),
    ];
    let owner = |name: &str| {
        let found = taken.iter().find(|(path, _)| *path == name);
        found.map(|(_, show)| *show)
    };
    for (path, name) in [
        ("free.mp4", "free.mp4"),
        ("A.mp4", "A (dub).mp4"),
        ("b.mp4", "b [154587].mp4"),
        ("c.mp4", "c (dub) [154587].mp4"),
        ("d.mp4", "d (dub) [154587].mp4"),
        ("e.mp4", "e (dub) [154587] (2).mp4"),
    ] {
        assert_eq!(apart(path, SHOW, Mode::Dub, owner), name);
    }
    assert_eq!(key("GA\u{308}.mp4"), key("g\u{e4}.mp4"));
}

proptest! {
    #[test]
    fn any_title_gives_a_name_every_system_takes(title in "\\PC{0,200}|[\\x00-\\u{10FFFF}]{0,60}", episode in "[0-9]{1,4}(\\.5)?") {
        let path = with_quality(&named("{title}/{title} {episode} {quality}.mp4", &title, &episode), Some("1080p"));
        prop_assert_eq!(path.split('/').count(), 2);
        let ending = format!("{episode} 1080p.mp4");
        prop_assert!(path.ends_with(&ending));
        for segment in path.split('/') {
            prop_assert!(!segment.is_empty() && segment.len() <= 121);
            prop_assert!(!segment.contains(|c: char| c.is_control() || "<>:\"\\|?*".contains(c)));
            prop_assert!(!segment.starts_with(['.', ' ']) && !segment.ends_with(['.', ' ']));
        }
    }
}
