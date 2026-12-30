// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

use async_trait::async_trait;
use moonreel_common::ids::AnilistId;
use moonreel_library::{
    CandidateShow, EpisodeCount, LibraryError, LibraryService, MetadataLookup, RelatedShow,
    ScanPhase,
};
use moonreel_storage::{Database, GroupKind, MatchStatus, MediaFileKind, NewLocalGroup};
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
                    status: None,
                    season_year: Some(2021),
                }]);
            } else if low.contains("make a girl") {
                out.push(vec![CandidateShow {
                    anilist_id: AnilistId(150972),
                    title_romaji: Some("Make a Girl".into()),
                    title_english: Some("Make a Girl".into()),
                    title_native: None,
                    synonyms: vec![],
                    format: Some("MOVIE".into()),
                    status: None,
                    season_year: Some(2025),
                }]);
            } else {
                out.push(vec![]);
            }
        }
        Ok(out)
    }

    async fn episodes(&self, _id: AnilistId) -> Result<EpisodeCount, LibraryError> {
        Ok(EpisodeCount::Unknown)
    }

    async fn relations(&self, id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
        if id == AnilistId(116589) {
            Ok(vec![RelatedShow {
                anilist_id: AnilistId(131586),
                relation: "SEQUEL".into(),
                format: Some("TV".into()),
                title_romaji: None,
                title_english: None,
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
                        status: None,
                        season_year: Some(2024),
                    }]
                })
                .collect())
        }

        async fn episodes(&self, _id: AnilistId) -> Result<EpisodeCount, LibraryError> {
            Ok(EpisodeCount::Unknown)
        }

        async fn relations(&self, id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
            if id == AnilistId(5001) {
                Ok(vec![RelatedShow {
                    anilist_id: AnilistId(5002),
                    relation: "SEQUEL".into(),
                    format: Some("TV".into()),
                    title_romaji: None,
                    title_english: None,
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

/// Every title is Season 1 of one show, whose sequels nobody can name.
struct NoSequels {
    fails: bool,
}

#[async_trait]
impl MetadataLookup for NoSequels {
    async fn search_titles(
        &self,
        titles: &[String],
    ) -> Result<Vec<Vec<CandidateShow>>, LibraryError> {
        Ok(titles.iter().map(|_| vec![starlight(&[])]).collect())
    }

    async fn episodes(&self, _id: AnilistId) -> Result<EpisodeCount, LibraryError> {
        Ok(EpisodeCount::Unknown)
    }

    async fn relations(&self, _id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
        if self.fails {
            return Err(LibraryError::Lookup("offline".into()));
        }
        Ok(vec![])
    }
}

fn starlight(synonyms: &[&str]) -> CandidateShow {
    CandidateShow {
        anilist_id: AnilistId(5001),
        title_english: Some("Starlight".into()),
        title_romaji: None,
        title_native: None,
        synonyms: synonyms.iter().map(ToString::to_string).collect(),
        format: Some("TV".into()),
        status: None,
        season_year: None,
    }
}

/// A library of one folder for each name, each with one episode.
async fn library_of(folders: &[&str]) -> (TempDir, Database, LibraryService) {
    let tmp = TempDir::new().unwrap();
    let db = Database::open(&tmp.path().join("db.sqlite")).await.unwrap();
    let service = LibraryService::new(db.clone());
    for folder in folders {
        let folder = tmp.path().join(folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("Episode - 01.mkv"), b"ep1").unwrap();
    }
    (tmp, db, service)
}

#[tokio::test]
async fn a_season_that_cannot_be_found_is_left_to_check() {
    for fails in [true, false] {
        let (tmp, _db, service) = library_of(&["Anime/Starlight Season 2"]).await;
        service.add_root(&tmp.path().join("Anime")).await.unwrap();
        service
            .scan_all(Some(&NoSequels { fails }), None)
            .await
            .unwrap();
        let groups = service.unmatched_groups().await.unwrap();
        assert_eq!(groups.len(), 1, "fails: {fails}");
        assert_eq!(groups[0].match_status, MatchStatus::NeedsReview);
        assert_eq!(groups[0].anilist_id, Some(AnilistId(5001)));
    }
}

/// Knows the first season alone, and counts how often it is asked for titles.
#[derive(Default)]
struct Counting {
    searches: AtomicU32,
    sequels_fail: bool,
}

impl Counting {
    fn searches(&self) -> u32 {
        self.searches.swap(0, Ordering::Relaxed)
    }
}

#[async_trait]
impl MetadataLookup for Counting {
    async fn search_titles(
        &self,
        titles: &[String],
    ) -> Result<Vec<Vec<CandidateShow>>, LibraryError> {
        self.searches.fetch_add(1, Ordering::Relaxed);
        Ok(titles.iter().map(|_| vec![starlight(&[])]).collect())
    }

    async fn episodes(&self, _id: AnilistId) -> Result<EpisodeCount, LibraryError> {
        Ok(EpisodeCount::Unknown)
    }

    async fn relations(&self, _id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
        if self.sequels_fail {
            return Err(LibraryError::Lookup("offline".into()));
        }
        Ok(vec![])
    }
}

#[tokio::test]
async fn what_was_answered_is_not_asked_again_at_every_scan() {
    // One that is to check, and one that nothing fits.
    let (tmp, db, service) = library_of(&["Anime/Starlight Season 2", "Anime/Nobody Knows"]).await;
    service.add_root(&tmp.path().join("Anime")).await.unwrap();
    let lookup = Counting::default();
    service.scan_all(Some(&lookup), None).await.unwrap();
    assert!(lookup.searches() > 0);
    service.scan_all(Some(&lookup), None).await.unwrap();
    assert_eq!(lookup.searches(), 0);

    // A new folder is asked for, and the others are not.
    let new = tmp.path().join("Anime/Starlight");
    fs::create_dir_all(&new).unwrap();
    fs::write(new.join("Episode - 01.mkv"), b"ep1").unwrap();
    let summary = service.scan_all(Some(&lookup), None).await.unwrap();
    assert_eq!((lookup.searches(), summary.groups_matched), (1, 1));

    // Asked for by hand.
    service.ask_again().await.unwrap();
    service.scan_all(Some(&lookup), None).await.unwrap();
    assert!(lookup.searches() > 0);

    // A day later, and with a clock that was set back.
    let now = moonreel_common::time::unix_now();
    for asked_at in [now - 24 * 3600, now + 3600] {
        for group in service.unmatched_groups().await.unwrap() {
            db.set_group_asked(group.id, asked_at).await.unwrap();
        }
        service.scan_all(Some(&lookup), None).await.unwrap();
        assert!(lookup.searches() > 0);
    }
}

#[tokio::test]
async fn a_folder_is_asked_for_again_when_it_is_read_otherwise() {
    let (tmp, db, service) = library_of(&["Anime/Nobody Knows"]).await;
    let root = service.add_root(&tmp.path().join("Anime")).await.unwrap();
    let lookup = Counting::default();
    service.scan_all(Some(&lookup), None).await.unwrap();
    assert!(lookup.searches() > 0);

    // As an older Moonreel may have read it.
    let group = service.unmatched_groups().await.unwrap().remove(0);
    let read = NewLocalGroup {
        root_id: root.id,
        rel_path: group.rel_path,
        parsed_title: group.parsed_title,
        parsed_season: group.parsed_season,
        parsed_part: group.parsed_part,
        parsed_year: Some(1999),
        inferred_kind: group.inferred_kind,
    };
    db.upsert_local_group(&read, 1).await.unwrap();
    service.scan_all(Some(&lookup), None).await.unwrap();
    assert!(lookup.searches() > 0);
}

#[tokio::test]
async fn a_season_whose_sequels_could_not_be_read_is_asked_for_at_the_next_scan() {
    let (tmp, _db, service) = library_of(&["Anime/Starlight Season 2"]).await;
    service.add_root(&tmp.path().join("Anime")).await.unwrap();
    let lookup = Counting {
        sequels_fail: true,
        ..Counting::default()
    };
    for _ in 0..2 {
        service.scan_all(Some(&lookup), None).await.unwrap();
        assert!(lookup.searches() > 0);
    }
}

/// AniList finds nothing for "Part 2" when it calls that part "Cour 2" itself.
#[tokio::test]
async fn a_part_that_anilist_calls_otherwise_is_found_from_the_plain_title() {
    struct Nier;
    #[async_trait]
    impl MetadataLookup for Nier {
        async fn search_titles(
            &self,
            titles: &[String],
        ) -> Result<Vec<Vec<CandidateShow>>, LibraryError> {
            let show = |id, title: &str| CandidateShow {
                anilist_id: AnilistId(id),
                title_english: Some(title.into()),
                ..starlight(&[])
            };
            Ok(titles
                .iter()
                .map(|title| match title.as_str() {
                    "NieR Automata Ver1.1a" => vec![
                        show(145665, "NieR:Automata Ver1.1a"),
                        show(167420, "NieR:Automata Ver1.1a Cour 2"),
                    ],
                    _ => vec![],
                })
                .collect())
        }

        async fn episodes(&self, _id: AnilistId) -> Result<EpisodeCount, LibraryError> {
            Ok(EpisodeCount::Unknown)
        }

        async fn relations(&self, id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
            assert_eq!(id, AnilistId(145665));
            Ok(vec![RelatedShow {
                anilist_id: AnilistId(167420),
                relation: "SEQUEL".into(),
                format: Some("TV".into()),
                title_romaji: None,
                title_english: None,
            }])
        }
    }

    let (tmp, db, service) = library_of(&[
        "Anime/NieR Automata Ver1.1a/NieR Automata Ver1.1a",
        "Anime/NieR Automata Ver1.1a/NieR Automata Ver1.1a Part 2",
    ])
    .await;
    service.add_root(&tmp.path().join("Anime")).await.unwrap();
    service.scan_all(Some(&Nier), None).await.unwrap();
    assert!(service.unmatched_groups().await.unwrap().is_empty());
    for show in [145665, 167420] {
        let files = db.local_files_for_show(AnilistId(show)).await.unwrap();
        assert_eq!(files.len(), 1, "{show}");
    }
}

#[tokio::test]
async fn a_synonym_that_names_the_season_is_not_followed_further() {
    struct Synonym;
    #[async_trait]
    impl MetadataLookup for Synonym {
        async fn search_titles(
            &self,
            titles: &[String],
        ) -> Result<Vec<Vec<CandidateShow>>, LibraryError> {
            let season_2 = starlight(&["Starlight Season 2"]);
            Ok(titles.iter().map(|_| vec![season_2.clone()]).collect())
        }

        async fn episodes(&self, _id: AnilistId) -> Result<EpisodeCount, LibraryError> {
            Ok(EpisodeCount::Unknown)
        }

        async fn relations(&self, _id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
            Ok(vec![RelatedShow {
                anilist_id: AnilistId(5003),
                relation: "SEQUEL".into(),
                format: Some("TV".into()),
                title_romaji: None,
                title_english: None,
            }])
        }
    }

    let (tmp, db, service) = library_of(&["Anime/Starlight Season 2"]).await;
    service.add_root(&tmp.path().join("Anime")).await.unwrap();
    service.scan_all(Some(&Synonym), None).await.unwrap();
    let files = db.local_files_for_show(AnilistId(5001)).await.unwrap();
    assert_eq!(files.len(), 1);
}

#[tokio::test]
async fn a_lookup_that_fails_leaves_no_folder_out() {
    struct Offline;
    #[async_trait]
    impl MetadataLookup for Offline {
        async fn search_titles(
            &self,
            _titles: &[String],
        ) -> Result<Vec<Vec<CandidateShow>>, LibraryError> {
            Err(LibraryError::Lookup("offline".into()))
        }

        async fn episodes(&self, _id: AnilistId) -> Result<EpisodeCount, LibraryError> {
            Ok(EpisodeCount::Unknown)
        }

        async fn relations(&self, _id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
            Err(LibraryError::Lookup("offline".into()))
        }
    }

    let (tmp, _db, service) = library_of(&["One/Starlight", "Two/Moonlight"]).await;
    service.add_root(&tmp.path().join("One")).await.unwrap();
    service.add_root(&tmp.path().join("Two")).await.unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    let result = service.scan_all(Some(&Offline), Some(&tx)).await;

    assert!(matches!(result, Err(LibraryError::Lookup(_))));
    assert_eq!(service.unmatched_groups().await.unwrap().len(), 2);
    drop(tx);
    let mut last = None;
    while let Some(progress) = rx.recv().await {
        last = Some(progress.phase);
    }
    assert_eq!(last, Some(ScanPhase::Done));
}

#[tokio::test]
async fn a_match_made_by_hand_during_a_scan_stays() {
    /// The user matches the folder while AniList is asked about it.
    struct Meanwhile(LibraryService, i64);
    #[async_trait]
    impl MetadataLookup for Meanwhile {
        async fn search_titles(
            &self,
            titles: &[String],
        ) -> Result<Vec<Vec<CandidateShow>>, LibraryError> {
            self.0.set_manual_match(self.1, Some(AnilistId(7))).await?;
            Ok(titles.iter().map(|_| vec![starlight(&[])]).collect())
        }

        async fn episodes(&self, _id: AnilistId) -> Result<EpisodeCount, LibraryError> {
            Ok(EpisodeCount::Unknown)
        }

        async fn relations(&self, _id: AnilistId) -> Result<Vec<RelatedShow>, LibraryError> {
            Ok(vec![])
        }
    }

    let (tmp, db, service) = library_of(&["Anime/Starlight"]).await;
    service.add_root(&tmp.path().join("Anime")).await.unwrap();
    service.scan_all(None, None).await.unwrap();
    let group = service.unmatched_groups().await.unwrap()[0].id;
    let lookup = Meanwhile(LibraryService::new(db.clone()), group);

    service.scan_all(Some(&lookup), None).await.unwrap();

    let group = db.local_group(group).await.unwrap().unwrap();
    assert_eq!((group.anilist_id, group.manual), (Some(AnilistId(7)), true));
    assert_eq!(
        db.local_files_for_show(AnilistId(7)).await.unwrap().len(),
        1
    );
}

#[tokio::test]
async fn a_folder_that_shares_files_with_another_is_refused() {
    let (tmp, _db, service) = library_of(&["Anime/Starlight", "Anime 2/Moonlight"]).await;
    let inner = tmp.path().join("Anime/Starlight");
    let outer = tmp.path().join("Anime");
    service.add_root(&inner).await.unwrap();
    let nested = service.add_root(&outer).await;
    assert!(matches!(nested, Err(LibraryError::RootNested(_))));

    service.add_root(&tmp.path().join("Anime 2")).await.unwrap();
    let nested = service
        .add_root(&tmp.path().join("Anime 2/Moonlight"))
        .await;
    assert!(matches!(nested, Err(LibraryError::RootNested(_))));
}

#[tokio::test]
async fn a_second_video_makes_an_episode_of_the_first() {
    let (tmp, db, service) = library_of(&[]).await;
    let folder = tmp.path().join("Anime/Starlight");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("01.mkv"), b"ep1").unwrap();
    service.add_root(&tmp.path().join("Anime")).await.unwrap();
    service.scan_all(None, None).await.unwrap();
    let group = service.unmatched_groups().await.unwrap()[0].id;
    let kinds = async || {
        let files = db.local_files_for_group(group).await.unwrap();
        files.iter().map(|file| file.kind).collect::<Vec<_>>()
    };
    assert_eq!(kinds().await, [MediaFileKind::Movie]);

    fs::write(folder.join("02.mkv"), b"ep2").unwrap();
    service.scan_all(None, None).await.unwrap();
    assert_eq!(kinds().await, [MediaFileKind::Episode; 2]);
}

#[tokio::test]
async fn a_folder_without_files_is_not_listed_as_unmatched() {
    let (tmp, db, service) = library_of(&["Anime/Starlight"]).await;
    service.add_root(&tmp.path().join("Anime")).await.unwrap();
    service.scan_all(None, None).await.unwrap();
    let group = service.unmatched_groups().await.unwrap()[0].id;

    fs::remove_dir_all(tmp.path().join("Anime/Starlight")).unwrap();
    service.scan_all(None, None).await.unwrap();

    assert!(service.unmatched_groups().await.unwrap().is_empty());
    // Its row stays: a drive that comes back finds its match.
    assert!(db.local_group(group).await.unwrap().is_some());
}

#[tokio::test]
async fn a_folder_that_is_as_it_was_is_not_written() {
    let dir = TempDir::new().unwrap();
    let db = Database::open(&dir.path().join("moonreel.db"))
        .await
        .unwrap();
    let root = db.add_library_root("/anime", "anime").await.unwrap();
    let mut group = NewLocalGroup {
        root_id: root.id,
        rel_path: "Show S01".to_owned(),
        parsed_title: "Show".to_owned(),
        parsed_season: Some(1),
        parsed_part: None,
        parsed_year: None,
        inferred_kind: GroupKind::Series,
    };
    let first = db.upsert_local_group(&group, 1).await.unwrap();
    assert_eq!(db.upsert_local_group(&group, 2).await.unwrap(), first);

    group.parsed_season = None;
    let changed = db.upsert_local_group(&group, 3).await.unwrap();
    assert_eq!((changed.id, changed.updated_at), (first.id, 3));
}
