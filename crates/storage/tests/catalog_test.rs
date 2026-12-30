// SPDX-License-Identifier: GPL-3.0-or-later

//! The catalog cache and the rows of the image cache.

#![allow(clippy::unwrap_used)]

use std::collections::HashSet;

use moonreel_common::ids::{
    AnilistId, EpisodeNumber, MalId, Mode, SourceRef, SourceRefKind, SourceShow,
};
use moonreel_storage::{
    CachedImage, Database, GroupKind, KnownShow, LibraryPatch, LibraryRules, LibraryStatus,
    MatchStatus, MediaFileKind, NewLocalGroup, NewLocalMediaFile, Picture, Position, Relation,
    ShowData, ShowDetailExtra, StudioEntry,
};
use tempfile::TempDir;

const SHOW: AnilistId = AnilistId(7);

async fn database() -> (TempDir, Database) {
    let folder = TempDir::new().unwrap();
    let database = Database::open(&folder.path().join("moonreel.db"))
        .await
        .unwrap();
    (folder, database)
}

fn studio() -> StudioEntry {
    StudioEntry {
        id: Some(3),
        name: "Studio".into(),
    }
}

fn show(id: AnilistId) -> ShowData {
    ShowData {
        anilist_id: id,
        mal_id: Some(MalId(70)),
        title_romaji: Some("Tou no Hi".into()),
        title_english: Some("Lighthouse".into()),
        title_native: None,
        synonyms: vec!["The Lighthouse".into()],
        format: Some("TV".into()),
        status: Some("RELEASING".into()),
        episodes_total: Some(12),
        duration_min: Some(24),
        season: Some("FALL".into()),
        season_year: Some(2026),
        start_date: Some("2026-10".into()),
        end_date: None,
        genres: vec!["Drama".into()],
        score: Some(81),
        synopsis: Some("A keeper.".into()),
        cover_url: Some("large".into()),
        cover_url_extra_large: Some("extra".into()),
        cover_color: Some("#1a2b3c".into()),
        banner_url: Some("banner".into()),
        next_airing_episode: Some(9),
        next_airing_at: Some(2_000_000_000),
        relations: vec![Relation {
            anilist_id: AnilistId(8),
            relation: "SEQUEL".into(),
            title_romaji: Some("Tou no Yoru".into()),
            title_english: None,
            format: Some("MOVIE".into()),
            cover_url: Some("related".into()),
            cover_color: None,
        }],
        extra: ShowDetailExtra {
            studios: vec![studio()],
            popularity: Some(12),
            ..Default::default()
        },
    }
}

#[tokio::test]
async fn every_stored_title_and_search_is_known_to_the_diagnostics_export() {
    let (_folder, database) = database().await;
    database.put_show(&show(AnilistId(7)), 100).await.unwrap();
    database.remember_search("tower of god", 100).await.unwrap();
    // As the source calls a show, which a line may hold too.
    let source = SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge {
                token: "sourceshow77".into(),
            },
        },
        title: "Lighthouse".into(),
        anilist_id: Some(AnilistId(7)),
        local_id: None,
        mal_id: None,
    };
    database.remember_shows(&[source], 100).await.unwrap();

    let words = database.private_words().await.unwrap();

    assert_eq!(words.searches, vec!["tower of god".to_owned()]);
    for (id, title) in [
        (7, "Tou no Hi"),
        (7, "Lighthouse"),
        (7, "The Lighthouse"),
        (8, "Tou no Yoru"),
        (7, "sourceshow77"),
    ] {
        let found = (Some(AnilistId(id)), title.to_owned());
        assert!(words.titles.contains(&found), "{title}");
    }
}

/// What a list carries of the same show.
fn listed(id: AnilistId) -> ShowData {
    ShowData {
        synopsis: Some("A…".into()),
        start_date: None,
        end_date: None,
        relations: Vec::new(),
        extra: ShowDetailExtra {
            studios: vec![studio()],
            ..Default::default()
        },
        ..show(id)
    }
}

#[tokio::test]
async fn a_show_comes_back_as_it_was_kept() {
    let (_folder, database) = database().await;

    database.put_show(&show(SHOW), 100).await.unwrap();

    let stored = database.show(SHOW).await.unwrap().unwrap();
    assert_eq!(stored.data, show(SHOW));
    assert_eq!((stored.fetched_at, stored.detail), (100, true));
    for (picture, url) in [(Picture::Cover, "extra"), (Picture::Banner, "banner")] {
        assert_eq!(
            database
                .picture_url(SHOW, picture)
                .await
                .unwrap()
                .as_deref(),
            Some(url)
        );
    }

    let smaller = ShowData {
        cover_url_extra_large: None,
        ..show(SHOW)
    };
    database.put_show(&smaller, 200).await.unwrap();
    let cover = database.picture_url(SHOW, Picture::Cover).await.unwrap();
    assert_eq!(cover.as_deref(), Some("large"));
}

#[tokio::test]
async fn a_list_updates_a_full_row_without_making_it_look_new() {
    let (_folder, database) = database().await;
    database.put_show(&show(SHOW), 100).await.unwrap();

    let fresh = ShowData {
        score: Some(90),
        ..listed(SHOW)
    };
    database.put_listed_shows(&[fresh], 500).await.unwrap();

    let stored = database.show(SHOW).await.unwrap().unwrap();
    assert_eq!(stored.data.score, Some(90));
    assert_eq!(stored.data.synopsis.as_deref(), Some("A keeper."));
    assert_eq!(stored.data.relations.len(), 1);
    assert_eq!(stored.data.extra.popularity, Some(12));
    assert_eq!((stored.fetched_at, stored.detail), (100, true));
}

#[tokio::test]
async fn a_list_brings_the_start_of_the_story_the_studio_and_the_banner() {
    let (_folder, database) = database().await;

    database
        .put_listed_shows(&[listed(SHOW)], 100)
        .await
        .unwrap();

    let stored = database.show(SHOW).await.unwrap().unwrap();
    assert_eq!(stored.data, listed(SHOW));
    assert!(!stored.detail);
}

#[test]
fn a_studio_that_was_stored_by_its_name_alone_is_read() {
    let stored = r#"{"studios":["Studio"],"producers":[{"id":3,"name":"Studio"}]}"#;
    let extra: ShowDetailExtra = serde_json::from_str(stored).unwrap();
    let unnumbered = StudioEntry {
        id: None,
        ..studio()
    };
    assert_eq!(extra.studios, [unnumbered]);
    assert_eq!(extra.producers, [studio()]);
}

#[tokio::test]
async fn an_answer_is_kept_until_it_is_old_or_another_takes_its_place() {
    let (_folder, database) = database().await;
    let read = async |key: &'static str| database.answer::<Vec<u32>>(key).await.unwrap();
    assert_eq!(read("a").await, None);

    database.put_answer("a", &[1, 2], 100).await.unwrap();
    database.put_answer("a", &[3], 200).await.unwrap();
    database.put_answer("b", &"no list", 300).await.unwrap();

    assert_eq!(read("a").await, Some((vec![3], 200)));
    // What cannot be read is as good as nothing.
    assert_eq!(read("b").await, None);
    database.prune_answers(200).await.unwrap();
    assert!(read("a").await.is_some());
    database.prune_answers(201).await.unwrap();
    assert_eq!(read("a").await, None);
}

#[tokio::test]
async fn an_airing_is_asked_about_once_it_may_be_out_of_date() {
    const HOUR: i64 = 3600;
    let (_folder, database) = database().await;
    let now = 1_000 * HOUR;
    for (id, airs, seen, status, list) in [
        (
            1,
            now + HOUR,
            now - 5 * HOUR,
            "RELEASING",
            LibraryStatus::Watching,
        ),
        (
            2,
            now + HOUR,
            now - 7 * HOUR,
            "RELEASING",
            LibraryStatus::Watching,
        ),
        // Aired since AniList was asked, one of them just now.
        (
            3,
            now - 2 * HOUR,
            now - 3 * HOUR,
            "RELEASING",
            LibraryStatus::Watching,
        ),
        (
            4,
            now - 60,
            now - 3 * HOUR,
            "RELEASING",
            LibraryStatus::Watching,
        ),
        (
            5,
            now - 2 * HOUR,
            now - 7 * HOUR,
            "FINISHED",
            LibraryStatus::Watching,
        ),
        (
            6,
            now - 2 * HOUR,
            now - 7 * HOUR,
            "RELEASING",
            LibraryStatus::Planning,
        ),
    ] {
        let id = AnilistId(id);
        let known = ShowData {
            status: Some(status.into()),
            next_airing_at: Some(airs),
            ..show(id)
        };
        database.put_show(&known, seen).await.unwrap();
        database.set_library_status(id, list, now).await.unwrap();
    }

    let due = database.airings_to_fetch(now).await.unwrap();

    assert_eq!(due, [2, 3].map(AnilistId));
}

#[tokio::test]
async fn what_was_watched_says_what_the_user_likes() {
    let (_folder, database) = database().await;
    let rules = LibraryRules {
        auto_add: false,
        auto_complete: false,
    };
    for (id, genres, episodes) in [
        (1, vec!["Drama", "Mystery"], vec!["1", "2", "3"]),
        (2, vec!["Comedy"], vec!["1"]),
        (3, vec!["Comedy", "Action"], vec!["1"]),
    ] {
        let id = AnilistId(id);
        let known = ShowData {
            genres: genres.into_iter().map(Into::into).collect(),
            ..show(id)
        };
        database.put_show(&known, 1).await.unwrap();
        let episodes: Vec<_> = episodes
            .into_iter()
            .map(|number| EpisodeNumber(number.into()))
            .collect();
        let marked = database.set_watched(id, &episodes, true, rules, i64::from(id.0));
        marked.await.unwrap();
    }

    let last = database.last_watched_shows(2).await.unwrap();
    assert_eq!(last, [3, 2].map(AnilistId));
    let genres = database.watched_genres(3).await.unwrap();
    assert_eq!(genres, ["Drama", "Mystery", "Comedy"]);
}

#[tokio::test]
async fn completed_shows_come_back_the_best_first_once_they_were_left_for_a_while() {
    let (_folder, database) = database().await;
    for (id, score, seen) in [(1, 60, 10), (2, 90, 20), (3, 90, 10), (4, 100, 500)] {
        let id = AnilistId(id);
        let position = Position {
            seconds: 1.0,
            duration: None,
            mode: Mode::Sub,
        };
        let episode = EpisodeNumber("1".into());
        let kept = database.put_position(id, &episode, position, seen);
        kept.await.unwrap();
        let completed = LibraryStatus::Completed;
        database
            .set_library_status(id, completed, seen)
            .await
            .unwrap();
        let patch = LibraryPatch {
            score: Some(Some(score)),
            ..Default::default()
        };
        database
            .change_library_entry(id, &patch, seen)
            .await
            .unwrap();
    }

    let shows = database.shows_to_rewatch(100, 2).await.unwrap();

    assert_eq!(shows, [3, 2].map(AnilistId));
    let statuses = database.library_statuses(&[AnilistId(1), SHOW]).await;
    let expected = [(AnilistId(1), LibraryStatus::Completed)];
    assert_eq!(statuses.unwrap(), expected.into());
    let on = database.shows_on(&[LibraryStatus::Completed]).await;
    assert_eq!(on.unwrap(), [4, 2, 1, 3].map(AnilistId));
}

#[tokio::test]
async fn the_files_on_disk_say_which_episodes_there_are() {
    let (_folder, database) = database().await;
    let root = database.add_library_root("/shows", "Shows").await;
    let root = root.unwrap().id;
    let [first, film] = [1, 2].map(AnilistId);
    for (id, path, episode, kind, added) in [
        (first, "a/1", Some("1"), MediaFileKind::Episode, 10),
        (first, "a/2", Some("2"), MediaFileKind::Episode, 11),
        (first, "a/extra", Some("3"), MediaFileKind::Extra, 12),
        (film, "b/film", None, MediaFileKind::Movie, 20),
    ] {
        let group = NewLocalGroup {
            root_id: root,
            rel_path: path.into(),
            parsed_title: path.into(),
            parsed_season: None,
            parsed_part: None,
            parsed_year: None,
            inferred_kind: GroupKind::Series,
        };
        let group = database.upsert_local_group(&group, added).await.unwrap().id;
        let file = NewLocalMediaFile {
            group_id: group,
            anilist_id: Some(id),
            path: format!("/shows/{path}"),
            size_bytes: 1,
            mtime_unix: 1,
            episode: episode.map(|number| EpisodeNumber(number.into())),
            kind,
            variant: None,
            sidecar_path: None,
            resolution: None,
            audio_tags: None,
            video_codec: None,
            release_group: None,
        };
        database.upsert_local_file(&file, added).await.unwrap();
        let matched = MatchStatus::Matched;
        let linked = database.set_group_match(group, Some(id), matched, None, false, added);
        linked.await.unwrap();
    }

    assert_eq!(database.shows_on_disk().await.unwrap(), [film, first]);
    let episodes = database.episodes_on_disk(&[first, film]).await.unwrap();
    let expected = [(first, "1"), (first, "2"), (film, "1")];
    let expected = expected.map(|(id, number)| (id, EpisodeNumber(number.into())));
    assert_eq!(
        episodes.keys().cloned().collect::<HashSet<_>>(),
        expected.into()
    );
    let file = episodes[&(first, EpisodeNumber("2".into()))];
    let file = database.local_file_by_id(file).await.unwrap().unwrap();
    assert_eq!(file.path, "/shows/a/2");
    let available = database
        .local_availability_of(&[first, SHOW])
        .await
        .unwrap();
    assert_eq!(available.len(), 1);
    assert_eq!(available[&first].episode_count, 2);

    // A file is a reason to keep what is known of its show, and to ask for it.
    assert_eq!(database.shows_to_fetch().await.unwrap(), [first, film]);
    for id in [first, film, SHOW] {
        database.put_show(&show(id), 100).await.unwrap();
    }
    assert_eq!(database.prune_shows(500).await.unwrap(), 1);
    assert!(database.show(first).await.unwrap().is_some());
    assert_eq!(database.show(SHOW).await.unwrap(), None);
}

#[tokio::test]
async fn anilist_replaces_a_stub_and_a_later_search_leaves_it() {
    let (_folder, database) = database().await;
    let found = SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge { token: "t".into() },
        },
        title: "Title of the source".into(),
        anilist_id: Some(SHOW),
        local_id: None,
        mal_id: None,
    };
    database
        .remember_shows(std::slice::from_ref(&found), 1)
        .await
        .unwrap();
    // A stub is no show of AniList's yet.
    assert_eq!(database.show(SHOW).await.unwrap(), None);
    let known = &database.known_shows(&[SHOW]).await.unwrap()[&SHOW];
    assert_eq!(known.stored, None);
    assert_eq!(known.name.as_deref(), Some("Title of the source"));

    database
        .put_listed_shows(&[listed(SHOW)], 100)
        .await
        .unwrap();
    database.remember_shows(&[found], 2).await.unwrap();

    let stored = database.show(SHOW).await.unwrap().unwrap();
    assert_eq!(stored.data.title_romaji.as_deref(), Some("Tou no Hi"));
    assert_eq!((stored.fetched_at, stored.detail), (100, false));
    // The source's own title stays beside the address.
    let source = database.latest_source(SHOW).await.unwrap().unwrap();
    assert_eq!(source.source_title.as_deref(), Some("Title of the source"));
}

#[tokio::test]
async fn old_rows_go_except_stubs_and_shows_of_the_user() {
    let (_folder, database) = database().await;
    let [old, watched, fresh, stub, listed] = [1, 2, 3, 4, 5].map(AnilistId);
    for id in [old, watched, listed] {
        database.put_show(&show(id), 100).await.unwrap();
    }
    database.put_show(&show(fresh), 900).await.unwrap();
    let found = SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge { token: "t".into() },
        },
        title: "Stub".into(),
        anilist_id: Some(stub),
        local_id: None,
        mal_id: None,
    };
    database.remember_shows(&[found], 1).await.unwrap();
    let position = Position {
        seconds: 1.0,
        duration: None,
        mode: Mode::Sub,
    };
    database
        .put_position(watched, &EpisodeNumber("1".into()), position, 50)
        .await
        .unwrap();

    database
        .set_library_status(listed, LibraryStatus::Planning, 50)
        .await
        .unwrap();

    assert_eq!(database.prune_shows(500).await.unwrap(), 1);

    assert_eq!(database.show(old).await.unwrap(), None);
    for id in [watched, fresh, listed] {
        assert!(database.show(id).await.unwrap().is_some(), "{id:?}");
    }
    let known = database.known_shows(&[stub]).await.unwrap();
    assert!(known[&stub].name.is_some());
}

#[tokio::test]
async fn a_flagged_show_that_nothing_names_keeps_its_flag_until_it_is_old() {
    let (_folder, database) = database().await;
    // No list loses a show that none had.
    assert!(!database.forget_flagged(SHOW, 100).await.unwrap());
    assert!(database.is_flagged(SHOW).await.unwrap());
    let known = database.known_shows(&[SHOW]).await.unwrap();
    assert_eq!(known[&SHOW], KnownShow::default());
    // The source names it later, and nothing of the user's does yet.
    let found = SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge { token: "t".into() },
        },
        title: "Stub".into(),
        anilist_id: Some(SHOW),
        local_id: None,
        mal_id: None,
    };
    database.remember_shows(&[found], 1).await.unwrap();
    assert!(database.is_flagged(SHOW).await.unwrap());

    assert_eq!(database.prune_shows(100).await.unwrap(), 0);
    assert_eq!(database.prune_shows(101).await.unwrap(), 1);
    assert!(!database.is_flagged(SHOW).await.unwrap());
}

#[tokio::test]
async fn a_row_that_a_list_brought_again_is_not_old() {
    let (_folder, database) = database().await;
    database.put_show(&show(SHOW), 100).await.unwrap();
    database
        .put_listed_shows(&[listed(SHOW)], 900)
        .await
        .unwrap();

    assert_eq!(database.prune_shows(500).await.unwrap(), 0);

    // The fields of the show page are as old as before.
    let stored = database.show(SHOW).await.unwrap().unwrap();
    assert_eq!((stored.fetched_at, stored.detail), (100, true));
}

#[tokio::test]
async fn pictures_are_listed_by_the_time_they_were_used() {
    let (_folder, database) = database().await;
    let image = |key: &str, used| CachedImage {
        key: key.into(),
        url: format!("url of {key}"),
        file: format!("aa/{key}"),
        bytes: 10,
        last_used_at: used,
    };
    database.put_image(&image("first", 1)).await.unwrap();
    database.put_image(&image("second", 2)).await.unwrap();

    database.use_image("first", 3).await.unwrap();

    let keys: Vec<_> = database
        .images_by_use()
        .await
        .unwrap()
        .into_iter()
        .map(|image| image.key)
        .collect();
    assert_eq!(keys, ["second", "first"]);
    assert_eq!(database.images_size().await.unwrap(), 20);
    database.remove_image("second").await.unwrap();
    assert_eq!(database.image("second").await.unwrap(), None);
    assert_eq!(
        database.image_files().await.unwrap(),
        ["aa/first".to_string()].into()
    );
}
