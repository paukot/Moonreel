// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole releases, with the names of folders and files as they are given out.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;

use async_trait::async_trait;
use moonreel_common::ids::AnilistId;
use moonreel_library::{
    CandidateShow, EpisodeCount, LibraryError, LibraryService, MetadataLookup, RelatedShow,
};
use moonreel_storage::{Database, GroupKind, LocalGroup, MatchStatus, NewLocalGroup, ShowData};
use tempfile::TempDir;

/// One entry of AniList: ID, format, status, episodes, the titles, and the ID of its sequel.
type Entry = (
    u32,
    &'static str,
    &'static str,
    Option<u32>,
    &'static [&'static str],
    Option<u32>,
);

const OUT: &str = "FINISHED";
const COMING: &str = "NOT_YET_RELEASED";

/// The shows of the releases below with those beside them, romaji title first.
#[rustfmt::skip]
const ANILIST: &[Entry] = &[
    (16498, "TV", OUT, Some(25), &["Shingeki no Kyojin", "Attack on Titan", "AoT"], Some(20958)),
    (20958, "TV", OUT, Some(12), &["Shingeki no Kyojin Season 2", "Attack on Titan Season 2"], Some(99147)),
    (99147, "TV", OUT, Some(12), &["Shingeki no Kyojin Season 3", "Attack on Titan Season 3"], Some(104578)),
    (104578, "TV", OUT, Some(10), &["Shingeki no Kyojin Season 3 Part 2", "Attack on Titan Season 3 Part 2"], Some(110277)),
    (110277, "TV", OUT, Some(16), &["Shingeki no Kyojin: The Final Season", "Attack on Titan Final Season"], Some(131681)),
    (131681, "TV", OUT, Some(12), &["Shingeki no Kyojin: The Final Season Part 2", "Attack on Titan Final Season Part 2"], Some(146984)),
    (146984, "SPECIAL", OUT, Some(1), &["Shingeki no Kyojin: The Final Season - Kanketsu-hen Zenpen"], Some(162314)),
    (162314, "SPECIAL", OUT, Some(1), &["Shingeki no Kyojin: The Final Season - Kanketsu-hen Kouhen"], None),
    (171748, "TV", OUT, Some(12), &["SHY: Tokyo Dakkan-hen", "SHY Season 2"], None),
    (217136, "TV", COMING, None, &["Grand Blue Season 4"], None),
    (161645, "TV", OUT, Some(24), &["Kusuriya no Hitorigoto", "The Apothecary Diaries"], Some(176301)),
    (176301, "TV", OUT, Some(24), &["Kusuriya no Hitorigoto 2nd Season", "The Apothecary Diaries Season 2"], Some(195516)),
    (195516, "TV", OUT, Some(12), &["Kusuriya no Hitorigoto 3rd Season", "The Apothecary Diaries Season 3"], Some(200927)),
    (200927, "TV", COMING, Some(12), &["Kusuriya no Hitorigoto 3rd Season Part 2", "The Apothecary Diaries Season 3 Cour 2"], None),
    (97940, "TV", OUT, Some(170), &["Black Clover"], Some(195604)),
    (195604, "TV", OUT, Some(13), &["Black Clover 2nd Season", "Black Clover Season 2"], Some(221654)),
    (221654, "TV", COMING, None, &["Black Clover Final Season"], None),
    (101280, "TV", OUT, Some(24), &["Tensei Shitara Slime Datta Ken", "That Time I Got Reincarnated as a Slime"], None),
    (182205, "TV", OUT, Some(24), &["Tensei Shitara Slime Datta Ken 4th Season Part 1 & 2", "That Time I Got Reincarnated as a Slime Season 4"], Some(217331)),
    (217331, "TV", COMING, None, &["Tensei Shitara Slime Datta Ken 4th Season Part 3 & Part 4"], Some(221468)),
    (221468, "TV", COMING, None, &["Tensei Shitara Slime Datta Ken 4th Season Part 5"], None),
    (113415, "TV", OUT, Some(24), &["Jujutsu Kaisen", "JUJUTSU KAISEN"], Some(145064)),
    (145064, "TV", OUT, Some(23), &["Jujutsu Kaisen 2nd Season", "JUJUTSU KAISEN Season 2"], Some(172463)),
    (172463, "TV", OUT, Some(12), &["Jujutsu Kaisen: Shimetsu Kaiyuu - Zenpen", "JUJUTSU KAISEN Season 3: The Culling Game Part 1", "Jujutsu Kaisen 3rd Season"], None),
    (120377, "ONA", OUT, Some(10), &["Cyberpunk: Edgerunners"], Some(195539)),
    (195539, "ONA", OUT, Some(10), &["Cyberpunk: Edgerunners 2", "Cyberpunk: Edgerunners II"], None),
    (21507, "TV", OUT, Some(12), &["Mob Psycho 100"], Some(101338)),
    (101338, "TV", OUT, Some(13), &["Mob Psycho 100 II"], Some(140439)),
    (140439, "TV", OUT, Some(12), &["Mob Psycho 100 III"], None),
    (339, "TV", OUT, Some(13), &["Serial Experiments Lain"], None),
    (5114, "TV", OUT, Some(64), &["Hagane no Renkinjutsushi: FULLMETAL ALCHEMIST", "Fullmetal Alchemist: Brotherhood"], None),
    (6421, "OVA", OUT, Some(4), &["Hagane no Renkinjutsushi: FULLMETAL ALCHEMIST OVA Collection", "Fullmetal Alchemist: Brotherhood OVA Collection"], None),
    (154587, "TV", OUT, Some(28), &["Sousou no Frieren", "Frieren: Beyond Journey\u{2019}s End"], Some(182255)),
    (182255, "TV", OUT, Some(10), &["Sousou no Frieren 2nd Season", "Frieren: Beyond Journey\u{2019}s End Season 2"], None),
    (9756, "TV", OUT, Some(12), &["Mahou Shoujo Madoka\u{2606}Magica", "Puella Magi Madoka Magica"], None),
    (116589, "TV", OUT, Some(11), &["86: Eighty Six", "86 EIGHTY-SIX"], Some(131586)),
    (131586, "TV", OUT, Some(12), &["86: Eighty Six Part 2", "86 EIGHTY-SIX Part 2"], None),
    (21827, "TV", OUT, Some(13), &["Violet Evergarden"], None),
    (206814, "TV", "RELEASING", None, &["Dragon Ball Super: Beerus"], None),
];

struct AniList;

fn entry(id: AnilistId) -> &'static Entry {
    ANILIST.iter().find(|entry| entry.0 == id.0).unwrap()
}

#[async_trait]
impl MetadataLookup for AniList {
    /// Every show that has one of the longer words asked for: more than AniList would find.
    async fn search_titles(
        &self,
        titles: &[String],
    ) -> Result<Vec<Vec<CandidateShow>>, LibraryError> {
        let found = |asked: &String| {
            let asked = asked.to_lowercase();
            let words: Vec<&str> = asked.split_whitespace().collect();
            let hits = ANILIST.iter().filter(|entry| {
                let titles = entry.4.join(" ").to_lowercase();
                words.iter().any(|word| titles.contains(word))
            });
            hits.map(|(id, format, status, _, titles, _)| CandidateShow {
                anilist_id: AnilistId(*id),
                title_romaji: Some(titles[0].into()),
                title_english: titles.get(1).map(ToString::to_string),
                title_native: None,
                synonyms: titles.iter().skip(2).map(ToString::to_string).collect(),
                format: Some((*format).into()),
                status: Some((*status).into()),
                season_year: None,
            })
            .collect()
        };
        Ok(titles.iter().map(found).collect())
    }

    async fn episodes(&self, id: AnilistId) -> Result<EpisodeCount, LibraryError> {
        let (_, _, status, count, ..) = entry(id);
        Ok(match (*status, *count) {
            (COMING, _) => EpisodeCount::Unknown,
            (_, Some(count)) => EpisodeCount::Known(count),
            ("RELEASING", None) => EpisodeCount::Open,
            _ => EpisodeCount::Unknown,
        })
    }

    async fn relations(&self, id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
        let sequel = entry(id).5.map(|id| entry(AnilistId(id)));
        Ok(sequel
            .map(|(id, format, _, _, titles, _)| RelatedShow {
                anilist_id: AnilistId(*id),
                relation: "SEQUEL".into(),
                format: Some((*format).into()),
                title_romaji: Some(titles[0].into()),
                title_english: titles.get(1).map(ToString::to_string),
            })
            .into_iter()
            .collect())
    }
}

/// A library folder with these files, all of them empty.
async fn library_of(files: &[String]) -> (TempDir, Database, LibraryService) {
    let tmp = TempDir::new().unwrap();
    let db = Database::open(&tmp.path().join("db.sqlite")).await.unwrap();
    let root = tmp.path().join("Downloads");
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"").unwrap();
    }
    let service = LibraryService::new(db.clone());
    service.add_root(&root).await.unwrap();
    (tmp, db, service)
}

async fn groups_of(db: &Database) -> BTreeMap<String, LocalGroup> {
    let mut groups = BTreeMap::new();
    let mut id = 1;
    while let Some(group) = db.local_group(id).await.unwrap() {
        groups.insert(group.rel_path.clone(), group);
        id += 1;
    }
    groups
}

#[tokio::test]
async fn a_folder_that_names_no_show_has_the_title_of_the_one_above() {
    const SNAFU: &str = "SNAFU S01-S03+OVA 1080p BDRip x265-EMBER/SNAFU S02+OVA 1080p x265-EMBER";
    let cases = [
        (
            "[Trix] Shingeki no Kyojin - AV1/Season 4",
            ("Shingeki no Kyojin", Some(4), GroupKind::Series),
        ),
        (
            "[Trix] Shingeki no Kyojin - AV1/OVAs",
            ("Shingeki no Kyojin", None, GroupKind::Ova),
        ),
        (
            "[Reaktor] Fullmetal Alchemist Brotherhood + OVA Complete v2 [1080p][x265]/OVA",
            ("Fullmetal Alchemist Brotherhood", None, GroupKind::Ova),
        ),
        (
            &format!("{SNAFU}/Series"),
            ("SNAFU", Some(2), GroupKind::Series),
        ),
        (&format!("{SNAFU}/OVA"), ("SNAFU", Some(2), GroupKind::Ova)),
        (
            "Violet Evergarden S01+Movies+OVA 1080p x265-EMBER/01. Season 1 + OVA",
            ("Violet Evergarden", Some(1), GroupKind::Series),
        ),
        (
            "Violet Evergarden S01+Movies+OVA 1080p x265-EMBER/02. Movies",
            ("Violet Evergarden", None, GroupKind::Movie),
        ),
        // A folder that names its show keeps that, and the library folder names none.
        ("86/86 Part 2", ("86", None, GroupKind::Series)),
        ("Season 2", ("Season 2", Some(2), GroupKind::Series)),
    ];
    let files: Vec<String> = cases
        .iter()
        .map(|(folder, _)| format!("{folder}/S01E01.mkv"))
        .collect();
    let (_tmp, _db, service) = library_of(&files).await;
    service.scan_all(None, None).await.unwrap();

    let groups = service.unmatched_groups().await.unwrap();
    let read: BTreeMap<_, _> = groups
        .iter()
        .map(|group| {
            let title = group.parsed_title.as_str();
            let name = (title, group.parsed_season, group.inferred_kind);
            (group.rel_path.as_str(), name)
        })
        .collect();
    for (folder, expected) in cases {
        assert_eq!(read[folder], expected, "{folder}");
    }
}

#[tokio::test]
async fn a_match_for_another_reading_of_the_name_is_to_check() {
    let (_tmp, db, _service) = library_of(&["Show 4th Season/01.mkv".into()]).await;
    let root_id = db.library_roots().await.unwrap()[0].id;
    let before = NewLocalGroup {
        root_id,
        rel_path: "Show 4th Season".into(),
        parsed_title: "Show 4th Season".into(),
        parsed_season: None,
        parsed_part: None,
        parsed_year: None,
        inferred_kind: GroupKind::Series,
    };
    let after = NewLocalGroup {
        parsed_title: "Show".into(),
        parsed_season: Some(4),
        ..before.clone()
    };
    let id = Some(AnilistId(7));
    for (manual, expected) in [
        (false, MatchStatus::NeedsReview),
        (true, MatchStatus::Matched),
    ] {
        let group = db.upsert_local_group(&before, 1).await.unwrap().id;
        db.set_group_match(group, id, MatchStatus::Matched, Some(1.0), manual, 1)
            .await
            .unwrap();
        let same = db.upsert_local_group(&before, 2).await.unwrap();
        assert_eq!(same.match_status, MatchStatus::Matched);
        let other = db.upsert_local_group(&after, 3).await.unwrap();
        assert_eq!((other.match_status, other.anilist_id), (expected, id));
    }
}

#[tokio::test]
async fn each_release_is_matched_with_its_own_season() {
    use MatchStatus::{Matched, NeedsReview, Unmatched};
    let cases = [
        (
            "[Trix] Shingeki no Kyojin - AV1/Season 1",
            Matched,
            Some(16498),
        ),
        (
            "[Trix] Shingeki no Kyojin - AV1/Season 2",
            Matched,
            Some(20958),
        ),
        (
            "[Trix] Shingeki no Kyojin - AV1/Season 3",
            Matched,
            Some(99147),
        ),
        // Four seasons on, with "Season 3 Part 2" on the way.
        (
            "[Trix] Shingeki no Kyojin - AV1/Season 4",
            Matched,
            Some(110277),
        ),
        // No OVA of it is known, and it is not the series.
        ("[Trix] Shingeki no Kyojin - AV1/OVAs", Unmatched, None),
        (
            "[Erai-raws] Tensei Shitara Slime Datta Ken 4th Season [1080p]",
            Matched,
            Some(182205),
        ),
        (
            "[Erai-raws] Kusuriya no Hitorigoto 3rd Season [1080p]",
            Matched,
            Some(195516),
        ),
        ("[SubsPlease] Black Clover (1080p)", Matched, Some(97940)),
        (
            "[Judas] Jujutsu Kaisen (Season 03) [1080p][HEVC x265 10bit]",
            Matched,
            Some(172463),
        ),
        (
            "Cyberpunk.Edgerunners.S02.1080p.WEB-DL.H.264-ToonsHub",
            Matched,
            Some(195539),
        ),
        ("Cyberpunk Edgerunners 2 S01", Matched, Some(195539)),
        ("[Judas] Mob Psycho 100 S1", Matched, Some(21507)),
        ("[Judas] Mob Psycho 100 S2", Matched, Some(101338)),
        (
            "[Judas] Mob Psycho 100 (Season 3) [1080p]",
            Matched,
            Some(140439),
        ),
        (
            "[Reaktor] Serial Experiments Lain - Complete [1080p]",
            Matched,
            Some(339),
        ),
        (
            "[Reaktor] Fullmetal Alchemist Brotherhood + OVA Complete v2 [1080p]",
            Matched,
            Some(5114),
        ),
        (
            "[Reaktor] Fullmetal Alchemist Brotherhood + OVA Complete v2 [1080p]/OVA",
            Matched,
            Some(6421),
        ),
        (
            "[ToonsHub] Frieren - Beyond Journey's End S01 [2160p] [Part 1]",
            Matched,
            Some(154587),
        ),
        (
            "[Erai-raws] Sousou no Frieren 2nd Season [1080p]",
            Matched,
            Some(182255),
        ),
        ("Mahou Shoujo Madoka Magica", Matched, Some(9756)),
        (
            "[SubsPlease] Dragon Ball Super - Beerus (1080p)",
            Matched,
            Some(206814),
        ),
        (
            "Violet Evergarden S01+Movies+OVA 1080p/01. Season 1 + OVA",
            Matched,
            Some(21827),
        ),
        (
            "Violet Evergarden S01+Movies+OVA 1080p/02. Movies",
            Unmatched,
            None,
        ),
        // A short name is likely this show, and is to check.
        ("86/86", NeedsReview, Some(116589)),
        ("86/86 Part 2", NeedsReview, Some(131586)),
        // AniList finds nothing without the apostrophe.
        (
            "JoJos.Bizarre.Adventure.S06.1080p.NF.WEB-DL.H.264-ToonsHub",
            Unmatched,
            None,
        ),
    ];
    let files: Vec<String> = cases
        .iter()
        .map(|(folder, ..)| format!("{folder}/S01E01.mkv"))
        .collect();
    let (_tmp, db, service) = library_of(&files).await;
    service.scan_all(Some(&AniList), None).await.unwrap();

    let groups: BTreeMap<_, _> = groups_of(&db).await;
    let wrong: Vec<_> = cases
        .iter()
        .filter(|(folder, status, id)| {
            let group = &groups[*folder];
            (group.match_status, group.anilist_id) != (*status, id.map(AnilistId))
        })
        .map(|(folder, ..)| {
            let group = &groups[*folder];
            (
                folder,
                group.match_status,
                group.anilist_id,
                group.confidence,
            )
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Keeps the shows as the app does with every answer of AniList.
async fn keep_shows(db: &Database) {
    let shows: Vec<ShowData> = ANILIST
        .iter()
        .map(|(id, format, status, episodes, titles, _)| ShowData {
            anilist_id: AnilistId(*id),
            title_romaji: Some(titles[0].into()),
            format: Some((*format).into()),
            status: Some((*status).into()),
            episodes_total: *episodes,
            mal_id: None,
            title_english: None,
            title_native: None,
            synonyms: vec![],
            duration_min: None,
            season: None,
            season_year: None,
            start_date: None,
            end_date: None,
            genres: vec![],
            score: None,
            synopsis: None,
            cover_url: None,
            cover_url_extra_large: None,
            cover_color: None,
            banner_url: None,
            next_airing_episode: None,
            next_airing_at: None,
            relations: vec![],
            extra: Default::default(),
        })
        .collect();
    db.put_listed_shows(&shows, 1).await.unwrap();
}

/// The show and episode that each file is linked to, by the name of the file.
async fn places_of(db: &Database) -> BTreeMap<String, (Option<u32>, String)> {
    let root = db.library_roots().await.unwrap()[0].id;
    let files = db.local_files_for_root(root).await.unwrap();
    files
        .into_iter()
        .map(|file| {
            let name = file.path.rsplit('/').next().unwrap().to_owned();
            let episode = file.episode.map(|number| number.0).unwrap_or_default();
            (name, (file.anilist_id.map(|id| id.0), episode))
        })
        .collect()
}

#[tokio::test]
async fn a_number_that_runs_on_is_placed_in_its_own_season() {
    let trix = |season: u32, episode: u32| {
        format!(
            "[Trix] Shingeki no Kyojin - AV1/Season {season}/\
             [Trix] Shingeki no Kyojin S0{season}E{episode:02} (BD 1080p AV1).mkv"
        )
    };
    let mut files: Vec<String> = [(1, 25), (2, 12), (3, 22), (4, 30)]
        .iter()
        .flat_map(|(season, last)| (1..=*last).map(|episode| trix(*season, episode)))
        .collect();
    files.extend(
        [
            "[SubsPlease] Kusuriya no Hitorigoto - 60 (1080p) [15C3E967].mkv",
            "[SubsPlease] Kusuriya no Hitorigoto - 61 (1080p) [15C3E968].mkv",
            "[Erai-raws] Kusuriya no Hitorigoto 3rd Season - 03 [1080p][A08588DE].mkv",
            "[Erai-raws] Kusuriya no Hitorigoto 2nd Season - 30 [1080p][A08588DF].mkv",
            "[SubsPlease] Black Clover - 177 (1080p) [A3E35911].mkv",
            "[SubsPlease] Black Clover - 170 (1080p) [A3E35912].mkv",
            "[SubsPlease] Dragon Ball Super - Beerus - 12 (1080p) [85F00880].mkv",
            "[Reaktor] Fullmetal Alchemist Brotherhood/OVA/FMA OVA - E1.mkv",
        ]
        .map(String::from),
    );
    let (_tmp, db, service) = library_of(&files).await;
    keep_shows(&db).await;
    service.scan_all(Some(&AniList), None).await.unwrap();

    let expected = [
        (files[0].as_str(), 16498, "1"),
        (&trix(2, 12), 20958, "12"),
        (&trix(3, 12), 99147, "12"),
        (&trix(3, 13), 104578, "1"),
        (&trix(3, 22), 104578, "10"),
        (&trix(4, 16), 110277, "16"),
        (&trix(4, 17), 131681, "1"),
        (&trix(4, 28), 131681, "12"),
        (&trix(4, 29), 146984, "1"),
        (&trix(4, 30), 162314, "1"),
        (&files[89], 195516, "12"),
        // The next part has not aired, so nothing is known to have episode 61.
        (&files[90], 161645, "61"),
        (&files[91], 195516, "3"),
        // Counted from the first season or from this one: nothing here tells.
        (&files[92], 176301, "30"),
        (&files[93], 195604, "7"),
        (&files[94], 97940, "170"),
        (&files[95], 206814, "12"),
        (&files[96], 6421, "1"),
    ];
    let places = places_of(&db).await;
    for (path, show, episode) in expected {
        let name = path.rsplit('/').next().unwrap();
        assert_eq!(places[name], (Some(show), episode.to_owned()), "{name}");
    }

    let again = service.scan_all(Some(&AniList), None).await.unwrap();
    assert_eq!(again.files_added_or_updated, 0);
    assert_eq!(places_of(&db).await, places);

    // A download that goes on changes a file, and not where it belongs.
    let root = db.library_roots().await.unwrap()[0].path.clone();
    fs::write(format!("{root}/{}", files[93]), b"more").unwrap();
    let changed = service.scan_all(None, None).await.unwrap();
    assert_eq!(changed.files_added_or_updated, 1);
    // A download that grew is not a new one.
    assert_eq!(changed.files_added, 0);
    assert_eq!(places_of(&db).await, places);
}

#[tokio::test]
async fn a_match_by_hand_takes_the_numbers_of_the_files() {
    let file = "[SubsPlease] Black Clover - 177 (1080p) [A3E35911].mkv";
    let (_tmp, db, service) = library_of(&[file.into()]).await;
    keep_shows(&db).await;
    service.scan_all(Some(&AniList), None).await.unwrap();
    assert_eq!(places_of(&db).await[file], (Some(195604), "7".into()));

    let group = groups_of(&db).await[file].id;
    for _ in 0..2 {
        service
            .set_manual_match(group, Some(AnilistId(97940)))
            .await
            .unwrap();
        service.scan_all(Some(&AniList), None).await.unwrap();
        assert_eq!(places_of(&db).await[file], (Some(97940), "177".into()));
    }
}

#[tokio::test]
async fn a_confirmed_guess_leaves_the_files_where_they_were_placed() {
    let file = "[SubsPlease] Black Clover - 177 (1080p) [A3E35911].mkv";
    let (_tmp, db, service) = library_of(&[file.into()]).await;
    keep_shows(&db).await;
    service.scan_all(Some(&AniList), None).await.unwrap();
    let group = groups_of(&db).await[file].clone();
    db.doubt_group_match(group.id).await.unwrap();

    service
        .set_manual_match(group.id, group.anilist_id)
        .await
        .unwrap();
    service.scan_all(Some(&AniList), None).await.unwrap();
    assert_eq!(places_of(&db).await[file], (Some(195604), "7".into()));
    assert!(service.unmatched_groups().await.unwrap().is_empty());
}

#[tokio::test]
async fn specials_that_are_more_than_their_show_has_are_to_check() {
    let folder = "[Reaktor] Fullmetal Alchemist Brotherhood/OVA";
    let files = [1, 9].map(|number| format!("{folder}/FMA OVA - E{number}.mkv"));
    let (_tmp, db, service) = library_of(&files).await;
    keep_shows(&db).await;
    service.scan_all(Some(&AniList), None).await.unwrap();
    let group = &groups_of(&db).await[folder];
    assert_eq!(
        (group.match_status, group.anilist_id),
        (MatchStatus::NeedsReview, Some(AnilistId(6421)))
    );
}
