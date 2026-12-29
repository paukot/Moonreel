// SPDX-License-Identifier: GPL-3.0-or-later

//! The catalog cache and the rows of the image cache.

#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{
    AnilistId, EpisodeNumber, MalId, Mode, QualityPref, SourceRef, SourceRefKind, SourceShow,
};
use moonreel_storage::settings::SubtitleHandling;
use moonreel_storage::{
    CachedImage, Database, FileSubtitles, LibraryStatus, NewDownload, NewFile, Picture, Position,
    Relation, ShowData,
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
        }],
        extra: Default::default(),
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
        synopsis: None,
        banner_url: None,
        start_date: None,
        end_date: None,
        relations: Vec::new(),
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
    for (picture, url) in [
        (Picture::Cover, "large"),
        (Picture::CoverExtraLarge, "extra"),
        (Picture::Banner, "banner"),
    ] {
        assert_eq!(
            database
                .picture_url(SHOW, picture)
                .await
                .unwrap()
                .as_deref(),
            Some(url)
        );
    }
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
    assert_eq!((stored.fetched_at, stored.detail), (100, true));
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
    let title = database.show_title(SHOW).await.unwrap();
    assert_eq!(title.as_deref(), Some("Title of the source"));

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
    let [old, watched, fresh, stub, listed, downloading, downloaded] =
        [1, 2, 3, 4, 5, 6, 7].map(AnilistId);
    for id in [old, watched, listed, downloading, downloaded] {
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

    let queued = |anilist_id| NewDownload {
        anilist_id,
        title: "Show".into(),
        episode: EpisodeNumber("1".into()),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Embed,
        temp_dir: "/t".into(),
        target_path: String::new(),
    };
    let jobs = [queued(downloading), queued(downloaded)];
    let job = database.add_downloads(&jobs, 50).await.unwrap().remove(1);
    let file = NewFile {
        anilist_id: downloaded,
        title: "Show".into(),
        episode: EpisodeNumber("1".into()),
        mode: Mode::Sub,
        path: "/v/1.mp4".into(),
        size_bytes: 1,
        quality: None,
        subtitles: FileSubtitles::None,
        sidecar: None,
        incomplete: None,
    };
    database.complete_download(&job, &file, 50).await.unwrap();
    database.delete_download(job.id).await.unwrap();

    assert_eq!(database.prune_shows(500).await.unwrap(), 1);

    assert_eq!(database.show(old).await.unwrap(), None);
    for id in [watched, fresh, listed, downloading, downloaded] {
        assert!(database.show(id).await.unwrap().is_some(), "{id:?}");
    }
    assert!(database.show_title(stub).await.unwrap().is_some());
}

#[tokio::test]
async fn a_flagged_show_that_nothing_names_keeps_its_flag_until_it_is_old() {
    let (_folder, database) = database().await;
    // No list loses a show that none had.
    assert!(!database.forget_flagged(SHOW, 100).await.unwrap());
    assert!(database.is_flagged(SHOW).await.unwrap());
    assert_eq!(database.show_title(SHOW).await.unwrap(), None);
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
