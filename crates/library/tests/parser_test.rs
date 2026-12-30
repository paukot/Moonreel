// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

use moonreel_common::ids::EpisodeNumber;
use moonreel_library::{Place, parse_folder_name, parse_video_stem};
use moonreel_storage::{GroupKind, MediaFileKind};

#[test]
fn parses_ember_season_folder_and_v2_episode() {
    let folder =
        parse_folder_name("Secrets of the Silent Witch S01 1080p Dual Audio WEBRip DD+ x265-EMBER");
    assert_eq!(folder.title, "Secrets of the Silent Witch");
    assert_eq!(folder.season, Some(1));
    assert_eq!(folder.release_group.as_deref(), Some("EMBER"));
    assert_eq!(folder.inferred_kind, GroupKind::Series);

    let file = parse_video_stem(
        "[EMBER] Silent Witch - Chinmoku no Majo no Kakushigoto - 03 V2",
        Place::Alone,
    );
    assert_eq!(file.title, "Silent Witch - Chinmoku no Majo no Kakushigoto");
    assert_eq!(file.episode, Some(EpisodeNumber("3".into())));
    assert_eq!(file.variant.as_deref(), Some("V2"));
    assert_eq!(file.release_group.as_deref(), Some("EMBER"));
    assert_eq!(file.kind, MediaFileKind::Episode);
}

#[test]
fn parses_underscore_and_part2_releases() {
    let file = parse_video_stem(
        "[DB]86 Part 2_-_01_(Dual Audio_10bit_BD1080p_x265)",
        Place::Alone,
    );
    assert_eq!(file.title, "86");
    assert_eq!(file.part, Some(2));
    assert_eq!(file.episode, Some(EpisodeNumber("1".into())));
    assert_eq!(file.resolution.as_deref(), Some("1080p"));
    assert_eq!(file.video_codec.as_deref(), Some("HEVC"));
    assert_eq!(file.audio_tags.as_deref(), Some("Dual Audio"));
    assert_eq!(file.release_group.as_deref(), Some("DB"));

    let cleo = parse_video_stem(
        "[Cleo]Fugou_Keiji_Balance_Unlimited_-_08_(Dual Audio_10bit_1080p_x265)",
        Place::Alone,
    );
    assert_eq!(cleo.title, "Fugou Keiji Balance Unlimited");
    assert_eq!(cleo.episode, Some(EpisodeNumber("8".into())));
    assert_eq!(cleo.release_group.as_deref(), Some("Cleo"));
}

#[test]
fn parses_decimal_special_and_alternate_color_cut() {
    let special = parse_video_stem(
        "[Judas] Vivy - Fluorite Eye's Song - S01E13.5",
        Place::Alone,
    );
    assert_eq!(special.title, "Vivy - Fluorite Eye's Song");
    assert_eq!(special.season, Some(1));
    assert_eq!(special.episode, Some(EpisodeNumber("13.5".into())));
    assert_eq!(special.kind, MediaFileKind::Special);

    let color = parse_video_stem("ef A Tale of Melodies - S01E10 - color", Place::Alone);
    assert_eq!(color.title, "ef A Tale of Melodies");
    assert_eq!(color.season, Some(1));
    assert_eq!(color.episode, Some(EpisodeNumber("10".into())));
    assert_eq!(color.variant.as_deref(), Some("color"));
    assert_eq!(color.kind, MediaFileKind::Episode);
}

#[test]
fn parses_dot_separated_scene_folder_and_trix_av1() {
    let folder = parse_folder_name("Chainsmoker.Cat.S01.1080p.NF.WEB-DL.MULTi.AAC2.0.H.264-VARYG");
    assert_eq!(folder.title, "Chainsmoker Cat");
    assert_eq!(folder.season, Some(1));
    assert_eq!(folder.release_group.as_deref(), Some("VARYG"));

    let trix = parse_video_stem(
        "[Trix] MARRIAGETOXIN S01E13 v2 [WEBRip 1080p AV1] (Dual Audio, Multi Subs)",
        Place::Alone,
    );
    assert_eq!(trix.title, "MARRIAGETOXIN");
    assert_eq!(trix.season, Some(1));
    assert_eq!(trix.episode, Some(EpisodeNumber("13".into())));
    assert_eq!(trix.video_codec.as_deref(), Some("AV1"));
    assert_eq!(trix.resolution.as_deref(), Some("1080p"));
}

#[test]
fn parses_standalone_movies_with_years_and_unicode() {
    let m1 = parse_video_stem(
        "Colorful.Stage.The.Movie.A.Miku.Who.Cant.Sing.2025.1080p.BluRay.DD+5.1.x265-Kawatare",
        Place::Alone,
    );
    assert_eq!(m1.title, "Colorful Stage The Movie A Miku Who Cant Sing");
    assert_eq!(m1.year, Some(2025));
    assert_eq!(m1.episode, None);
    assert_eq!(m1.kind, MediaFileKind::Movie);
    assert_eq!(m1.release_group.as_deref(), Some("Kawatare"));

    let m2 = parse_video_stem(
        "[DKB] Kobayashi-san Chi no Maid Dragon - Samishigariya no Ryuu - [1080p][BD][HEVC x265 10bit][Multi-Subs][Movie][F06D658F]",
        Place::Alone,
    );
    assert_eq!(
        m2.title,
        "Kobayashi-san Chi no Maid Dragon - Samishigariya no Ryuu"
    );
    assert_eq!(m2.kind, MediaFileKind::Movie);
    assert_eq!(m2.episode, None);

    let m3 = parse_video_stem("[WHP] Bâan -The Boundaries of Adulthood", Place::Alone);
    assert_eq!(m3.title, "Bâan -The Boundaries of Adulthood");
    assert_eq!(m3.kind, MediaFileKind::Movie);
    assert_eq!(m3.release_group.as_deref(), Some("WHP"));

    let m4 = parse_video_stem(
        "[WonderhoyRips] Puella Magi Madoka Magica the Movie -Walpurgisnacht Rising- (2026) [720p CAM V1][H.264][AAC][JPN][ESP HC + ENG Sub]",
        Place::Alone,
    );
    assert_eq!(
        m4.title,
        "Puella Magi Madoka Magica the Movie -Walpurgisnacht Rising-"
    );
    assert_eq!(m4.year, Some(2026));
    assert_eq!(m4.kind, MediaFileKind::Movie);
    assert_eq!(m4.resolution.as_deref(), Some("720p"));
}

#[test]
fn extras_directory_forces_extra_kind() {
    let extra = parse_video_stem("NCOP 01", Place::Extras);
    assert_eq!(extra.kind, MediaFileKind::Extra);
}

#[test]
fn an_episode_is_told_from_the_name_and_the_videos_beside_it() {
    use MediaFileKind::{Episode, Extra, Movie};
    let cases = [
        // With a mark the number counts wherever the file lies.
        ("Show E01", Place::Alone, Some("1"), Episode),
        ("Show EP07 [1080p]", Place::Alone, Some("7"), Episode),
        ("S01E01-E02", Place::Alone, Some("1"), Episode),
        ("Show S01E03E04", Place::Alone, Some("3"), Episode),
        // Without one, only beside other videos.
        ("01", Place::Series, Some("1"), Episode),
        ("01 - The Beginning", Place::Series, Some("1"), Episode),
        ("02. The End", Place::Series, Some("2"), Episode),
        ("[Group] Show 01 [1080p]", Place::Series, Some("1"), Episode),
        ("Show 12v2 1080p", Place::Series, Some("12"), Episode),
        ("Mob Psycho 100", Place::Alone, None, Movie),
        ("Show Movie 2", Place::Series, None, Movie),
        ("Show 2019", Place::Series, None, Movie),
        ("Show The Way", Place::Series, None, Movie),
        ("NCOP 01", Place::Extras, None, Extra),
    ];
    for (name, place, episode, kind) in cases {
        let file = parse_video_stem(name, place);
        let found = file.episode.as_ref().map(|number| number.0.as_str());
        assert_eq!((found, file.kind), (episode, kind), "{name}");
    }
    let file = parse_video_stem("[Group] Show 01 [1080p]", Place::Series);
    assert_eq!(file.title, "Show");
}

#[test]
fn a_release_group_with_a_technical_word_in_its_name_is_kept() {
    for group in ["SubsPlease", "HorribleSubs", "English"] {
        let file = parse_video_stem(&format!("[{group}] Show - 01 (1080p)"), Place::Alone);
        assert_eq!(file.release_group.as_deref(), Some(group));
    }
    for tag in ["BD 1080p", "Multi-Subs", "10bit"] {
        let file = parse_video_stem(&format!("[{tag}] Show - 01"), Place::Alone);
        assert_eq!(file.release_group, None, "{tag}");
    }
}
