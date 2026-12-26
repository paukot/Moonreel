// SPDX-License-Identifier: GPL-3.0-or-later

use proptest::prelude::*;
use proptest::test_runner::RngSeed;

use super::{NormalTitle, normalise};

fn title(words: &str, season: Option<u32>, part: Option<u32>, year: Option<u32>) -> NormalTitle {
    NormalTitle {
        words: words.split_whitespace().map(str::to_owned).collect(),
        season,
        part,
        year,
        ending: String::new(),
    }
}

#[test]
fn letters_and_signs_take_one_form() {
    for (raw, words) in [
        ("Cowboy Bebop", "cowboy bebop"),
        ("  COWBOY\u{3000}bebop ", "cowboy bebop"),
        ("Ｃｌａｎｎａｄ", "clannad"),
        ("Steins;Gate", "steins gate"),
        ("Lucky☆Star", "lucky star"),
        ("SPY×FAMILY", "spy x family"),
        ("Spice & Wolf", "spice and wolf"),
        ("Hell's Paradise", "hells paradise"),
        ("Hell’s Paradise", "hells paradise"),
        ("Rozen Maiden: Träumend", "rozen maiden traumend"),
        ("Pokémon", "pokemon"),
        ("The Seven Deadly Sins", "seven deadly sins"),
        ("The The", "the the"),
        // The marks of Japanese are letters of their own.
        ("ガンダム", "ガンダム"),
        ("Ranma ½", "ranma 1/2"),
        (
            "Evangelion: 2.0 You Can (Not) Advance",
            "evangelion 2.0 you can not advance",
        ),
        ("", ""),
    ] {
        assert_eq!(normalise(raw), title(words, None, None, None), "{raw}");
    }
}

#[test]
fn a_season_has_one_form_and_a_part_is_not_one() {
    for (raw, season, part) in [
        ("Title 2nd Season", Some(2), None),
        ("Title Second Season", Some(2), None),
        ("Title Season 2", Some(2), None),
        ("Title Season Two", Some(2), None),
        ("Title Season II", Some(2), None),
        ("Title S2", Some(2), None),
        ("Title S02", Some(2), None),
        ("Title season2", Some(2), None),
        ("Title II", Some(2), None),
        ("Title 2", Some(2), None),
        ("Title 1st Season", Some(1), None),
        ("Title Part 2", None, Some(2)),
        ("Title 2nd Part", None, Some(2)),
        ("Title Cour 2", None, Some(2)),
        ("Title 2nd Cour", None, Some(2)),
        ("Title Season 3 Part 2", Some(3), Some(2)),
        ("Title 3rd Season Part II", Some(3), Some(2)),
        ("Title 3 Part 2", Some(3), Some(2)),
        ("Title III: Part 2", Some(3), Some(2)),
        ("Title Part 2 Season 3", Some(3), Some(2)),
        ("Title the 3rd", Some(3), None),
        ("Title the Third Part 5", Some(3), Some(5)),
        ("Title III: Part 5", Some(3), Some(5)),
        ("Title 2nd Season 2nd Cour", Some(2), Some(2)),
    ] {
        assert_eq!(normalise(raw), title("title", season, part, None), "{raw}");
    }
}

#[test]
fn some_numbers_belong_to_the_name() {
    for (raw, words, season) in [
        ("Mob Psycho 100", "mob psycho 100", None),
        ("Mob Psycho 100 3", "mob psycho 100", Some(3)),
        ("Mobile Suit Gundam 00", "mobile suit gundam 00", None),
        ("Steins;Gate 0", "steins gate 0", None),
        ("7 Seeds", "7 seeds", None),
        ("7 Seeds 2", "7 seeds", Some(2)),
        ("22/7", "22/7", None),
        // Read as a third season, on both sides of a comparison.
        ("Persona 3 the Movie 2", "persona movie 2", Some(3)),
        ("Major 2nd", "major 2nd", None),
        ("Major 2nd 2nd Season", "major 2nd", Some(2)),
        ("Major 2nd Season 2", "major 2nd", Some(2)),
        ("Major 2nd Season", "major", Some(2)),
        ("The First Slam Dunk", "first slam dunk", None),
        ("Code Geass R2", "code geass r", Some(2)),
        ("PERSONA5 the Animation", "persona animation", Some(5)),
        ("3gatsu no Lion", "3 gatsu no lion", None),
        ("Durarara!!×2 Shou", "durarara x shou", Some(2)),
        ("Durarara!!x2 Shou", "durarara x shou", Some(2)),
        ("NieR:Automata Ver1.1a", "nier automata ver 1.1 a", None),
        ("Ranma½", "ranma 1/2", None),
        ("The Final Season", "final season", None),
        // Nothing but a marker is a name.
        ("Season 2", "season 2", None),
        ("S2", "s2", None),
        // The first number of a kind counts.
        ("Title Season 2 Season 3", "title season 3", Some(2)),
    ] {
        assert_eq!(normalise(raw), title(words, season, None, None), "{raw}");
    }
}

#[test]
fn the_tail_goes_and_its_year_is_kept() {
    for (raw, words, year) in [
        ("Title (TV)", "title", None),
        ("Title (Dub)", "title", None),
        ("Title [Sub]", "title", None),
        ("Title (2019)", "title", Some(2019)),
        ("Title (TV) (2019) (Dub)", "title", Some(2019)),
        ("Title 2019", "title", Some(2019)),
        ("Title (Movie)", "title movie", None),
        ("Title (TV) Extra", "title tv extra", None),
        ("Yamato 2199", "yamato 2199", None),
        ("(2019)", "2019", None),
        ("2019", "2019", None),
        ("[Oshi no Ko]", "oshi no ko", None),
    ] {
        assert_eq!(normalise(raw), title(words, None, None, year), "{raw}");
    }
}

#[test]
fn signs_after_the_last_word_are_kept() {
    for (raw, ending) in [
        ("K-ON!!", "!!"),
        ("Ｋ-ＯＮ！！", "!!"),
        ("Gintama’", "'"),
        ("Hajimemashita◎", "◎"),
        ("Title! (TV)", "!"),
        ("[Title]", ""),
        ("Title -Subtitle-", ""),
        ("Title!! Season 2", ""),
        ("!!!", "!!!"),
        ("", ""),
    ] {
        assert_eq!(normalise(raw).ending, ending, "{raw}");
    }
}

/// A fixed seed: the same cases on every run (AGENTS.md, Conventions).
fn config() -> ProptestConfig {
    ProptestConfig {
        rng_seed: RngSeed::Fixed(12),
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// A name without a number, a marker or a word that is dropped.
fn name() -> impl Strategy<Value = String> {
    proptest::collection::vec("[b-hj-r]{3,9}", 1..6).prop_map(|words| words.join(" "))
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn any_text_gives_clean_words(raw in any::<String>()) {
        for word in normalise(&raw).words {
            prop_assert!(!word.is_empty());
            prop_assert!(!word.contains(char::is_whitespace));
        }
    }

    #[test]
    fn case_and_spaces_do_not_count(raw in "[a-zA-Z0-9 :!'().×&-]{0,40}") {
        let loose = raw.replace(' ', "  ");
        prop_assert_eq!(normalise(&raw), normalise(&loose));
        prop_assert_eq!(normalise(&raw), normalise(&raw.to_uppercase()));
        prop_assert_eq!(normalise(&raw), normalise(&raw.to_lowercase()));
    }

    #[test]
    fn a_marker_never_changes_the_name(name in name(), season in 1_u32..20, part in 1_u32..20) {
        let bare = normalise(&name);
        let found = normalise(&format!("{name} Season {season} Part {part}"));
        prop_assert_eq!(&found.words, &bare.words);
        prop_assert_eq!((found.season, found.part), (Some(season), Some(part)));
        prop_assert_eq!(normalise(&format!("{name}: {season}")).season, Some(season));
    }
}
