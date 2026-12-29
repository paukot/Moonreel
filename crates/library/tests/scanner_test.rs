// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use async_trait::async_trait;
use moonreel_common::ids::AnilistId;
use moonreel_library::{CandidateShow, LibraryError, LibraryService, MetadataLookup, RelatedShow};
use moonreel_storage::{Database, MatchStatus, MediaFileKind};
use tempfile::TempDir;

struct FakeLookup;

#[async_trait]
impl MetadataLookup for FakeLookup {
    async fn search_titles(
        &self,
        titles: &[String],
    ) -> Result<Vec<Vec<CandidateShow>>, LibraryError> {
        let mut out = Vec::with_capacity(titles.len());
        for title in titles {
            let low = title.to_ascii_lowercase();
            if low.contains("86") {
                out.push(vec![CandidateShow {
                    anilist_id: AnilistId(116589),
                    title_romaji: Some("86: Eighty Six".into()),
                    title_english: Some("86".into()),
                    title_native: None,
                    synonyms: vec![],
                    format: Some("TV".into()),
                    season_year: Some(2021),
                    episodes: Some(11),
                }]);
            } else if low.contains("make a girl") {
                out.push(vec![CandidateShow {
                    anilist_id: AnilistId(150972),
                    title_romaji: Some("Make a Girl".into()),
                    title_english: Some("Make a Girl".into()),
                    title_native: None,
                    synonyms: vec![],
                    format: Some("MOVIE".into()),
                    season_year: Some(2025),
                    episodes: Some(1),
                }]);
            } else {
                out.push(vec![]);
            }
        }
        Ok(out)
    }

    async fn relations(&self, id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
        if id == AnilistId(116589) {
            Ok(vec![RelatedShow {
                anilist_id: AnilistId(131586),
                relation: "SEQUEL".into(),
                format: Some("TV".into()),
                title: "86: Eighty Six Part 2".into(),
            }])
        } else {
            Ok(vec![])
        }
    }
}

#[tokio::test]
async fn scans_multi_cour_extras_sidecar_movie_and_incremental_rescan() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("moonreel.db");
    let media_root = dir.path().join("Downloads");

    // 1. Nested multi-cour folder with Extras and sidecar subtitle
    let s1 = media_root.join("86").join("86");
    let s1_extras = s1.join("Extras");
    let s2 = media_root.join("86").join("86 Part 2");
    fs::create_dir_all(&s1_extras).unwrap();
    fs::create_dir_all(&s2).unwrap();

    fs::write(
        s1.join("[DB]86_-_01_(Dual Audio_10bit_BD1080p_x265).mkv"),
        b"ep1",
    )
    .unwrap();
    fs::write(
        s1.join("[DB]86_-_01_(Dual Audio_10bit_BD1080p_x265).en.ass"),
        b"sub",
    )
    .unwrap();
    fs::write(s1_extras.join("NCOP.mkv"), b"op").unwrap();
    fs::write(
        s2.join("[DB]86 Part 2_-_01_(Dual Audio_10bit_BD1080p_x265).mkv"),
        b"p2ep1",
    )
    .unwrap();

    // 2. Standalone movie directly at root
    fs::write(
        media_root.join("[No.0.Is.No.1.In.My.Heart] Make a Girl (BD 1080p).mkv"),
        b"movie",
    )
    .unwrap();

    // 3. Unmatched folder
    let unknown = media_root.join("Some Completely Unknown Fan Project");
    fs::create_dir_all(&unknown).unwrap();
    fs::write(unknown.join("Unknown - 01.mkv"), b"unk").unwrap();

    let db = Database::open(&db_path).await.unwrap();
    let service = LibraryService::new(db.clone());
    let root = service.add_root(&media_root).await.unwrap();

    // First scan
    let summary = service.scan_all(Some(&FakeLookup), None).await.unwrap();
    assert_eq!(summary.roots_scanned, 1);
    assert_eq!(summary.files_found, 5);
    assert_eq!(summary.files_added_or_updated, 5);
    assert_eq!(summary.groups_total, 4);

    // Check 86 Part 1 files (1 episode with sidecar + 1 extra)
    let p1_files = db.local_files_for_show(AnilistId(116589)).await.unwrap();
    assert_eq!(p1_files.len(), 2);
    let ep1 = p1_files
        .iter()
        .find(|f| f.kind == MediaFileKind::Episode)
        .unwrap();
    assert!(
        ep1.sidecar_path
            .as_deref()
            .is_some_and(|p| p.ends_with(".en.ass"))
    );
    assert!(p1_files.iter().any(|f| f.kind == MediaFileKind::Extra));

    // Check 86 Part 2 followed SEQUEL relation to 131586
    let p2_files = db.local_files_for_show(AnilistId(131586)).await.unwrap();
    assert_eq!(p2_files.len(), 1);

    // Check standalone movie matched 150972
    let movie_files = db.local_files_for_show(AnilistId(150972)).await.unwrap();
    assert_eq!(movie_files.len(), 1);
    assert_eq!(movie_files[0].kind, MediaFileKind::Movie);

    // Check unmatched group surfaced
    let unmatched = service.unmatched_groups().await.unwrap();
    assert_eq!(unmatched.len(), 1);
    assert_eq!(unmatched[0].match_status, MatchStatus::Unmatched);

    // Incremental second scan: 0 files updated
    let second = service.scan_all(Some(&FakeLookup), None).await.unwrap();
    assert_eq!(second.files_found, 5);
    assert_eq!(second.files_added_or_updated, 0);

    // Delete a file on disk and rescan: marked missing
    fs::remove_file(s2.join("[DB]86 Part 2_-_01_(Dual Audio_10bit_BD1080p_x265).mkv")).unwrap();
    let third = service.scan_all(Some(&FakeLookup), None).await.unwrap();
    assert_eq!(third.files_marked_missing, 1);

    let avail = db.local_availability_map().await.unwrap();
    assert!(
        avail
            .get(&AnilistId(116589))
            .is_some_and(|a| a.episode_count == 1 && a.extra_count == 1)
    );
    assert!(
        avail
            .get(&AnilistId(150972))
            .is_some_and(|a| a.movie_count == 1)
    );
    assert!(!avail.contains_key(&AnilistId(131586)));

    service.remove_root(root.id).await.unwrap();
    assert!(service.roots().await.unwrap().is_empty());
}

#[tokio::test]
async fn incremental_scan_picks_up_added_and_removed_sidecar_subtitles() {
    let tmp = TempDir::new().unwrap();
    let db_path = tmp.path().join("db.sqlite");
    let media_root = tmp.path().join("Anime");
    let show_dir = media_root.join("86");
    fs::create_dir_all(&show_dir).unwrap();
    let video = show_dir.join("86 - 01.mkv");
    fs::write(&video, b"video").unwrap();

    let db = Database::open(&db_path).await.unwrap();
    let service = LibraryService::new(db.clone());
    service.add_root(&media_root).await.unwrap();

    let first = service.scan_all(Some(&FakeLookup), None).await.unwrap();
    assert_eq!(first.files_added_or_updated, 1);
    let files = db.local_files_for_show(AnilistId(116589)).await.unwrap();
    assert!(files[0].sidecar_path.is_none());

    // Add a sidecar subtitle without touching the video file itself.
    let sub = show_dir.join("86 - 01.en.ass");
    fs::write(&sub, b"[Script Info]").unwrap();
    let second = service.scan_all(Some(&FakeLookup), None).await.unwrap();
    assert_eq!(second.files_added_or_updated, 1);
    let files = db.local_files_for_show(AnilistId(116589)).await.unwrap();
    assert!(
        files[0]
            .sidecar_path
            .as_deref()
            .is_some_and(|p| p.ends_with(".en.ass"))
    );

    // Remove the sidecar subtitle without touching the video file.
    fs::remove_file(&sub).unwrap();
    let third = service.scan_all(Some(&FakeLookup), None).await.unwrap();
    assert_eq!(third.files_added_or_updated, 1);
    let files = db.local_files_for_show(AnilistId(116589)).await.unwrap();
    assert!(files[0].sidecar_path.is_none());
}

#[tokio::test]
async fn scan_all_skips_missing_root_and_continues_remaining_roots() {
    let tmp = TempDir::new().unwrap();
    let db_path = tmp.path().join("db.sqlite");
    let vanished_root = tmp.path().join("RemovableDrive");
    let active_root = tmp.path().join("LocalAnime");
    fs::create_dir_all(&vanished_root).unwrap();
    fs::create_dir_all(active_root.join("86")).unwrap();
    fs::write(active_root.join("86").join("86 - 01.mkv"), b"ep1").unwrap();

    let db = Database::open(&db_path).await.unwrap();
    let service = LibraryService::new(db.clone());
    service.add_root(&vanished_root).await.unwrap();
    service.add_root(&active_root).await.unwrap();

    // Simulate unmounting the first drive before scan_all runs.
    fs::remove_dir_all(&vanished_root).unwrap();

    let summary = service.scan_all(Some(&FakeLookup), None).await.unwrap();
    assert_eq!(summary.roots_scanned, 1);
    assert_eq!(summary.files_found, 1);
}

#[cfg(unix)]
#[tokio::test]
async fn scanner_follows_symlinks_without_infinite_cycle() {
    use std::os::unix::fs::symlink;

    let tmp = TempDir::new().unwrap();
    let db_path = tmp.path().join("db.sqlite");
    let downloads = tmp.path().join("Downloads");
    let library = tmp.path().join("Library");
    fs::create_dir_all(downloads.join("86")).unwrap();
    fs::write(downloads.join("86").join("86 - 01.mkv"), b"ep1").unwrap();
    fs::create_dir_all(&library).unwrap();

    symlink(downloads.join("86"), library.join("86")).unwrap();
    // Self-referential symlink cycle inside the library root must not hang.
    symlink(&library, library.join("loop")).unwrap();

    let db = Database::open(&db_path).await.unwrap();
    let service = LibraryService::new(db.clone());
    service.add_root(&library).await.unwrap();

    let summary = service.scan_all(Some(&FakeLookup), None).await.unwrap();
    assert_eq!(summary.files_found, 1);
    assert_eq!(summary.files_added_or_updated, 1);
}

#[tokio::test]
async fn season_2_follows_sequel_even_when_season_1_title_contains_year_2024() {
    struct YearLookup;
    #[async_trait]
    impl MetadataLookup for YearLookup {
        async fn search_titles(
            &self,
            titles: &[String],
        ) -> Result<Vec<Vec<CandidateShow>>, LibraryError> {
            Ok(titles
                .iter()
                .map(|_| {
                    vec![CandidateShow {
                        anilist_id: AnilistId(5001),
                        title_english: Some("Starlight 2024".into()),
                        title_romaji: Some("Starlight 2024".into()),
                        title_native: None,
                        synonyms: vec![],
                        format: Some("TV".into()),
                        season_year: Some(2024),
                        episodes: Some(12),
                    }]
                })
                .collect())
        }

        async fn relations(&self, id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
            if id == AnilistId(5001) {
                Ok(vec![RelatedShow {
                    anilist_id: AnilistId(5002),
                    relation: "SEQUEL".into(),
                    format: Some("TV".into()),
                    title: "Starlight Season 2".into(),
                }])
            } else {
                Ok(vec![])
            }
        }
    }

    let tmp = TempDir::new().unwrap();
    let db_path = tmp.path().join("db.sqlite");
    let root = tmp.path().join("Anime");
    let s2 = root.join("Starlight 2024 Season 2");
    fs::create_dir_all(&s2).unwrap();
    fs::write(s2.join("Starlight - 01.mkv"), b"s2e1").unwrap();

    let db = Database::open(&db_path).await.unwrap();
    let service = LibraryService::new(db.clone());
    service.add_root(&root).await.unwrap();

    let summary = service.scan_all(Some(&YearLookup), None).await.unwrap();
    assert_eq!(summary.groups_matched, 1);
    let s2_files = db.local_files_for_show(AnilistId(5002)).await.unwrap();
    assert_eq!(s2_files.len(), 1);
}
