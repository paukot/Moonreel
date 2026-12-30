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

#[test]
fn a_folder_is_named_by_its_show_and_not_by_what_the_release_adds() {
    use GroupKind::{Movie, Ova, Series, Special};
    let cases = [
        (
            "[Reaktor] Serial Experiments Lain - Complete [1080p][x265][10-bit][Dual-Audio]",
            "Serial Experiments Lain",
            None,
            Series,
        ),
        (
            "[Reaktor] Fullmetal Alchemist Brotherhood + OVA Complete v2 [1080p][x265][10-bit][Dual-Audio]",
            "Fullmetal Alchemist Brotherhood",
            None,
            Series,
        ),
        (
            "[Judas] Jujutsu Kaisen (Season 03) [1080p][HEVC x265 10bit][Dual-Audio][Multi-Subs]",
            "Jujutsu Kaisen",
            Some(3),
            Series,
        ),
        (
            "[SubsPlease] Spirit Circle (01-07) (1080p) [Batch]",
            "Spirit Circle",
            None,
            Series,
        ),
        (
            "[Trix] Shingeki no Kyojin - AV1",
            "Shingeki no Kyojin",
            None,
            Series,
        ),
        (
            "SNAFU S01+OVA 1080p Dual Audio BDRip 10 bits DD x265-EMBER",
            "SNAFU",
            Some(1),
            Series,
        ),
        ("Show 2nd Season", "Show", Some(2), Series),
        ("Show (3rd Season)", "Show", Some(3), Series),
        ("Show OVAs", "Show OVAs", None, Ova),
        ("Show Movies", "Show Movies", None, Movie),
        ("Show S00", "Show", Some(0), Special),
        // Words that belong to the title stay in it.
        ("The Complete Show", "The Complete Show", None, Series),
        (
            "Show Complete Edition",
            "Show Complete Edition",
            None,
            Series,
        ),
        ("The 2nd Show", "The 2nd Show", None, Series),
        ("Mob Psycho 100", "Mob Psycho 100", None, Series),
        ("86", "86", None, Series),
    ];
    for (name, title, season, kind) in cases {
        let folder = parse_folder_name(name);
        assert_eq!(
            (folder.title.as_str(), folder.season, folder.inferred_kind),
            (title, season, kind),
            "{name}"
        );
    }
}

#[test]
fn the_files_of_real_releases_are_read() {
    use MediaFileKind::{Episode, Extra, Movie, Ova, Special};
    use Place::{Alone, Series};
    let cases = [
        (
            "[Erai-raws] Kusuriya no Hitorigoto 3rd Season - 03 [1080p CR WEB-DL AVC AAC][MultiSub][A08588DE]",
            Alone,
            ("Kusuriya no Hitorigoto", Some(3), Some("3"), Episode),
        ),
        (
            "[SubsPlease] Kusuriya no Hitorigoto - 60 (1080p) [15C3E967]",
            Alone,
            ("Kusuriya no Hitorigoto", None, Some("60"), Episode),
        ),
        (
            "[SubsPlease] Dragon Ball Super - Beerus - 12 (1080p) [85F00880]",
            Alone,
            ("Dragon Ball Super - Beerus", None, Some("12"), Episode),
        ),
        (
            "Cyberpunk.Edgerunners.S02E01.1080p.TWITCH.WEB-DL.ENG.AAC2.0.H.264-ToonsHub",
            Alone,
            ("Cyberpunk Edgerunners", Some(2), Some("1"), Episode),
        ),
        (
            "THE.GHOST.IN.THE.SHELL.S01E10.EPISODE.10.BRAIN.DRAIN.iii.GHOST.COAST.EPILOGUE.1080p.AMZN.WEB-DL.DUAL.DDP2.0.H.265.MSubs-ToonsHub",
            Alone,
            ("THE GHOST IN THE SHELL", Some(1), Some("10"), Episode),
        ),
        (
            "[Judas] JUJUTSU KAISEN - S03E01v2",
            Series,
            ("JUJUTSU KAISEN", Some(3), Some("1"), Episode),
        ),
        (
            "[Reaktor] Fullmetal Alchemist Brotherhood - E64 v2 [1080p][x265][10-bit][Dual-Audio]",
            Series,
            ("Fullmetal Alchemist Brotherhood", None, Some("64"), Episode),
        ),
        (
            "[Reaktor] Fullmetal Alchemist Brotherhood OVA - E1 v2 [1080p][x265][10-bit][Dual-Audio]",
            Series,
            ("Fullmetal Alchemist Brotherhood OVA", None, Some("1"), Ova),
        ),
        (
            "Frieren- Beyond Journey's End E9 Aura the Guillotine 2160p B-Global WEB-DL x264 [Japanese] (AAC 2.0) MSubs_ToonsHub_",
            Series,
            ("Frieren- Beyond Journey's End", None, Some("9"), Episode),
        ),
        (
            "[Trix] Shingeki no Kyojin S04E30 (89) END (BD 1080p AV1) [1BBF47E3]",
            Series,
            ("Shingeki no Kyojin", Some(4), Some("30"), Episode),
        ),
        (
            "[Trix] Shingeki no Kyojin S00E07 (OAD1) (BD 1080p AV1) [8D20582B]",
            Series,
            ("Shingeki no Kyojin", Some(0), Some("7"), Ova),
        ),
        (
            "[Trix] Shingeki no Kyojin S00E15 - No Regrets (Part 1) (BD 1080p AV1) [A19D8F2C]",
            Series,
            ("Shingeki no Kyojin", Some(0), Some("15"), Special),
        ),
        (
            "[DB]Nichijou_-_00_(Dual Audio_10bit_BD1080p_x265)",
            Series,
            ("Nichijou", None, Some("0"), Special),
        ),
        (
            "[DB]Nichijou_-_ED_(10bit_BD1080p_x265)",
            Series,
            ("Nichijou", None, None, Extra),
        ),
        ("Show - OP2", Series, ("Show", None, None, Extra)),
        // Without a dash or other videos these are titles.
        ("Vitamin E2", Alone, ("Vitamin E2", None, None, Movie)),
        ("Show Ed", Alone, ("Show Ed", None, None, Movie)),
    ];
    for (name, place, expected) in cases {
        let file = parse_video_stem(name, place);
        let episode = file.episode.as_ref().map(|number| number.0.as_str());
        assert_eq!(
            (file.title.as_str(), file.season, episode, file.kind),
            expected,
            "{name}"
        );
    }
}
