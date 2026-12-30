// SPDX-License-Identifier: GPL-3.0-or-later

//! Whole releases, with the names of folders and files as they are given out.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;

use moonreel_common::ids::AnilistId;
use moonreel_library::LibraryService;
use moonreel_storage::{Database, GroupKind, MatchStatus, NewLocalGroup};
use tempfile::TempDir;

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
            ("Violet Evergarden", Some(1), GroupKind::Movie),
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
