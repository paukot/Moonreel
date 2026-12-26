// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{
    AnilistId, EpisodeNumber, LocalId, MalId, Mode, SourceRef, SourceRefKind, SourceShow,
};
use moonreel_storage::{Database, Guess, GuessOutcome, HealthRow, PackRow, StoredSource};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, SqliteConnection};
use tempfile::TempDir;

const SHOW: AnilistId = AnilistId(7);

struct Fixture {
    folder: TempDir,
    database: Database,
}

impl Fixture {
    async fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let database = Database::open(&folder.path().join("test.db"))
            .await
            .unwrap();
        Self { folder, database }
    }

    async fn plain(&self) -> SqliteConnection {
        SqliteConnectOptions::new()
            .filename(self.folder.path().join("test.db"))
            .connect()
            .await
            .unwrap()
    }

    async fn run(&self, sql: &'static str) {
        sqlx::raw_sql(sql)
            .execute(&mut self.plain().await)
            .await
            .unwrap();
    }

    async fn number(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(&mut self.plain().await)
            .await
            .unwrap()
    }
}

fn show(kind: SourceRefKind, title: &str) -> SourceShow {
    SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind,
        },
        title: title.into(),
        anilist_id: Some(SHOW),
        local_id: None,
        mal_id: None,
    }
}

fn bridge(token: &str, title: &str) -> SourceShow {
    let token = token.into();
    show(SourceRefKind::Bridge { token }, title)
}

fn fallback(query: &str, index: u32, title: &str) -> SourceShow {
    let kind = SourceRefKind::Fallback {
        query: query.into(),
        index,
        title: title.into(),
    };
    show(kind, title)
}

#[tokio::test]
async fn a_search_never_replaces_what_anilist_gave() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let title = async || db.show_title(SHOW).await.unwrap().unwrap();

    let mut found = bridge("t", "First");
    found.mal_id = Some(MalId(70));
    db.remember_shows(&[found], 1).await.unwrap();
    assert_eq!(title().await, "First");

    // A stub follows the source, and a missing MAL ID does not remove a known one.
    db.remember_shows(&[bridge("t", "Second")], 2)
        .await
        .unwrap();
    assert_eq!(title().await, "Second");
    assert_eq!(fixture.number("SELECT mal_id FROM shows").await, 70);

    fixture
        .run("UPDATE shows SET title_romaji = 'Full', fetched_at = 5")
        .await;
    db.remember_shows(&[bridge("t", "Third")], 3).await.unwrap();
    assert_eq!(title().await, "Full");
}

#[tokio::test]
async fn one_row_holds_an_address_for_each_mode() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let by_token = bridge("t", "Show");
    let by_query = fallback("show", 2, "Show");

    db.remember_shows(std::slice::from_ref(&by_token), 1)
        .await
        .unwrap();
    assert!(db.replace_source(SHOW, &by_query, None, 2).await.unwrap());

    for address in [&by_token.source_ref, &by_query.source_ref] {
        let row = db.source_by_address(address).await.unwrap().unwrap();
        assert_eq!(row.anilist_id, SHOW);
        assert_eq!(row.bridge().as_ref(), Some(&by_token.source_ref));
        assert_eq!(row.fallback().as_ref(), Some(&by_query.source_ref));
    }

    let address = &by_query.source_ref;
    let forget = async |address, wrong_title| {
        let forgotten = db.forget_fallback_source(SHOW, address, wrong_title).await;
        forgotten.unwrap();
    };
    // Not when the show has got another address since.
    let old = fallback("q", 99, "Show").source_ref;
    forget(&old, false).await;
    let source = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
    assert!(source.fallback().is_some());
    forget(address, false).await;
    let row = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
    assert_eq!(row.fallback(), None);
    assert!(row.bridge().is_some());
    assert_eq!(row.source_title.as_deref(), Some("Show"));
    db.replace_source(SHOW, &by_query, None, 3).await.unwrap();
    forget(address, true).await;
    let row = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
    assert_eq!(row.source_title, None, "it was that of another show");
    assert_eq!(db.source_of(SHOW, "another").await.unwrap(), None);
}

#[tokio::test]
async fn the_users_choice_survives_a_search() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let chosen = bridge("chosen", "Show");
    db.remember_shows(std::slice::from_ref(&chosen), 1)
        .await
        .unwrap();
    fixture.run("UPDATE source_refs SET manual = 1").await;

    db.remember_shows(&[bridge("other", "Show")], 2)
        .await
        .unwrap();
    let row = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
    assert_eq!(row.bridge(), Some(chosen.source_ref));

    db.replace_source(SHOW, &fallback("show", 1, "Show"), None, 3)
        .await
        .unwrap();
    let row = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
    assert!(row.manual && row.fallback().is_some());
}

/// The search for a show takes a while, and the user can choose a result meanwhile.
#[tokio::test]
async fn what_a_show_has_got_since_is_not_replaced() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let chosen = fallback("other", 4, "Chosen");
    let choice = StoredSource::chosen(SHOW, &chosen, 1);
    db.choose_source(SHOW, &choice).await.unwrap();

    let old = fallback("show", 1, "Show").source_ref;
    for began_with in [None, Some(&old)] {
        let found = fallback("show", 2, "Show");
        let replaced = db.replace_source(SHOW, &found, began_with, 2).await;
        assert!(!replaced.unwrap());
        let row = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
        assert_eq!(row.fallback().as_ref(), Some(&chosen.source_ref));
    }
}

#[tokio::test]
async fn a_repeated_search_keeps_the_local_ids() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let addresses = [
        fallback("x", 1, "One").source_ref,
        fallback("x", 2, "Two").source_ref,
    ];

    let first = db.remember_unmatched(&addresses, 10).await.unwrap();
    assert_eq!(db.remember_unmatched(&addresses, 20).await.unwrap(), first);
    let moved = [fallback("x", 1, "Two").source_ref];
    let third = db.remember_unmatched(&moved, 5).await.unwrap()[0];
    assert!(!first.contains(&third));

    db.delete_unmatched_before(20).await.unwrap();
    assert_eq!(
        db.unmatched_show(first[0]).await.unwrap(),
        Some(addresses[0].clone())
    );
    assert_eq!(db.unmatched_show(third).await.unwrap(), None);
    assert_eq!(db.unmatched_show(LocalId(99)).await.unwrap(), None);
}

#[tokio::test]
async fn episode_lists_are_kept_per_mode() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let list = ["1", "2.5"].map(|number| EpisodeNumber(number.into()));

    let show = fallback("show", 1, "Show");
    db.replace_source(SHOW, &show, None, 1).await.unwrap();
    let put = async |address| {
        let stored = db.put_source_episodes(SHOW, address, None, &list, 9).await;
        stored.unwrap()
    };
    let another = fallback("show", 2, "Show").source_ref;
    assert!(!put(&another).await);
    assert!(put(&show.source_ref).await);
    let read = |mode| db.source_episodes(SHOW, "made-up", mode);
    assert_eq!(read(None).await.unwrap(), Some((list.to_vec(), 9)));
    assert_eq!(read(Some(Mode::Dub)).await.unwrap(), None);

    db.delete_source_episodes(SHOW, "made-up").await.unwrap();
    assert_eq!(read(None).await.unwrap(), None);
}

fn pack(id: &str, origin: &str) -> PackRow {
    PackRow {
        id: id.into(),
        ani_cli_version: "1".into(),
        ani_cli_sha256: format!("hash of {id}"),
        provider: "made-up".into(),
        bridge_protocol: Some(1),
        bridge_sha256: Some("b".into()),
        origin: origin.into(),
        fallback_only: false,
        mode_scope: Some("links".into()),
        installed_at: 1,
    }
}

#[tokio::test]
async fn one_pack_is_active() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    assert_eq!(db.active_pack().await.unwrap(), None);

    let (old, new) = (pack("old", "bundled"), pack("new", "bundled"));
    db.activate_pack(&old).await.unwrap();
    db.activate_pack(&new).await.unwrap();
    assert_eq!(db.active_pack().await.unwrap(), Some(new.clone()));

    db.mark_fallback_only("new").await.unwrap();
    assert!(db.pack("new").await.unwrap().unwrap().fallback_only);
    let later = PackRow {
        installed_at: 99,
        ..new.clone()
    };
    // The mark holds as long as the files do, whatever another activation found meanwhile.
    db.activate_pack(&later).await.unwrap();
    assert!(db.pack("new").await.unwrap().unwrap().fallback_only);
    let repaired = PackRow {
        bridge_sha256: Some("another".into()),
        ..new
    };
    db.activate_pack(&repaired).await.unwrap();
    assert_eq!(db.pack("new").await.unwrap(), Some(repaired));

    db.delete_bundled_packs_except("new").await.unwrap();
    assert_eq!(db.pack("old").await.unwrap(), None);
}

#[tokio::test]
async fn only_untested_packs_that_are_not_revoked_are_accepted() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    for (id, origin) in [("a", "bundled"), ("b", "untested"), ("c", "untested")] {
        db.activate_pack(&pack(id, origin)).await.unwrap();
    }
    fixture
        .run("UPDATE engine_packs SET state = 'revoked' WHERE id = 'c'")
        .await;
    assert_eq!(db.accepted_scripts().await.unwrap(), ["hash of b"]);
}

#[tokio::test]
async fn the_health_log_keeps_its_newest_rows() {
    let fixture = Fixture::new().await;
    let row = |at| HealthRow {
        at,
        op: "search".into(),
        pack_id: "p".into(),
        mode: "bridge".into(),
        outcome: "ok".into(),
        show_key: None,
        duration_ms: 1,
    };
    for at in 1..=503 {
        fixture.database.add_health(&row(at)).await.unwrap();
    }
    assert_eq!(
        fixture.number("SELECT count(*) FROM engine_health").await,
        500
    );
    assert_eq!(fixture.number("SELECT min(at) FROM engine_health").await, 4);
    assert_eq!(fixture.database.health(1).await.unwrap(), [row(503)]);
}

#[tokio::test]
async fn a_tentative_guess_asks_to_be_checked_until_the_source_confirms_it() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let near_tie = Guess {
        confidence: 0.97,
        needs_check: true,
    };
    let found = fallback("q", 1, "Title");
    let kept = db.remember_guess(SHOW, &found, near_tie, 10).await;
    assert_eq!(kept.unwrap(), GuessOutcome::Kept);
    let source = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
    assert_eq!((source.confidence, source.verified), (Some(0.97), false));
    assert!(source.needs_check);

    // The same show at another place is still a guess.
    let moved = SourceShow {
        anilist_id: None,
        ..fallback("q", 2, "Title")
    };
    let old = Some(&found.source_ref);
    db.replace_source(SHOW, &moved, old, 11).await.unwrap();
    let source = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
    assert!(source.needs_check);

    // A resolve at the old place ends late.
    let confirm = async |address| {
        db.confirm_source(SHOW, address, None, 12).await.unwrap();
        db.source_of(SHOW, "made-up").await.unwrap().unwrap()
    };
    assert!(!confirm(&found.source_ref).await.verified);
    let source = confirm(&moved.source_ref).await;
    assert!(source.verified && !source.needs_check);
    // From here on no guess replaces it.
    let other = fallback("q", 5, "Other");
    let kept = db.remember_guess(SHOW, &other, near_tie, 13).await;
    assert_eq!(kept.unwrap(), GuessOutcome::Refused);
    let kept = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
    assert_eq!(kept, source);
}

#[tokio::test]
async fn a_guess_never_replaces_what_the_user_chose() {
    let fixture = Fixture::new().await;
    fixture
        .run(
            "INSERT INTO source_refs (anilist_id, provider, kind, token, manual, updated_at)
             VALUES (7, 'made-up', 'bridge', 't', 1, 1)",
        )
        .await;
    let guess = Guess {
        confidence: 1.0,
        needs_check: false,
    };
    let db = &fixture.database;
    let found = fallback("q", 1, "Title");
    let kept = db.remember_guess(SHOW, &found, guess, 10).await;
    assert_eq!(kept.unwrap(), GuessOutcome::Refused);
    let source = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
    assert!(source.manual && source.fallback().is_none());
}

const GUESS: Guess = Guess {
    confidence: 0.97,
    needs_check: false,
};

#[tokio::test]
async fn only_what_compared_titles_gave_is_a_guess() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let is_guess = async || {
        let source = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
        source.is_guess()
    };
    let found = fallback("q", 1, "Title");
    let found_by_title = SourceShow {
        anilist_id: None,
        ..found.clone()
    };

    // Looked up for a known show: its address may be wrong, but not its ID.
    db.replace_source(SHOW, &found_by_title, None, 1)
        .await
        .unwrap();
    assert!(!is_guess().await);
    db.remember_guess(SHOW, &found, GUESS, 2).await.unwrap();
    assert!(is_guess().await);
    let address = &found.source_ref;
    db.confirm_source(SHOW, address, None, 3).await.unwrap();
    assert!(!is_guess().await);
    // Found again elsewhere, the ID stays confirmed.
    db.replace_source(SHOW, &found_by_title, Some(address), 4)
        .await
        .unwrap();
    assert!(!is_guess().await);
}

#[tokio::test]
async fn a_choice_replaces_the_addresses_and_lists_of_its_provider() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let old = bridge("t", "Old");
    let address = &old.source_ref;
    db.remember_shows(std::slice::from_ref(&old), 1)
        .await
        .unwrap();
    let list = [EpisodeNumber("1".into())];
    db.put_source_episodes(SHOW, address, None, &list, 1)
        .await
        .unwrap();

    let chosen = SourceShow {
        anilist_id: Some(AnilistId(8)),
        ..fallback("q", 3, "Other")
    };
    db.choose_source(SHOW, &StoredSource::chosen(SHOW, &chosen, 9))
        .await
        .unwrap();

    let source = db.source_of(SHOW, "made-up").await.unwrap().unwrap();
    assert!(source.manual && !source.verified && !source.needs_check);
    assert_eq!(source.bridge(), None);
    assert_eq!(source.fallback(), Some(chosen.source_ref));
    assert_eq!(
        db.source_episodes(SHOW, "made-up", None).await.unwrap(),
        None
    );
    // No search and no guess changes it from here on.
    db.remember_shows(&[bridge("t", "Old")], 10).await.unwrap();
    assert_eq!(
        db.source_of(SHOW, "made-up").await.unwrap(),
        Some(source.clone())
    );
}

/// Whatever order the rows were written in.
#[tokio::test]
async fn an_address_answers_with_the_users_word_then_the_sources_then_a_guess() {
    let fixture = Fixture::new().await;
    let db = &fixture.database;
    let found = fallback("q", 1, "Title");
    let answer = async || {
        let row = db.source_by_address(&found.source_ref).await.unwrap();
        row.unwrap().anilist_id
    };
    let (chosen, confirmed) = (AnilistId(8), AnilistId(9));
    let choice = StoredSource::chosen(chosen, &found, 1);
    db.remember_shows(
        &[SourceShow {
            anilist_id: Some(confirmed),
            ..found.clone()
        }],
        2,
    )
    .await
    .unwrap();
    db.remember_guess(SHOW, &found, GUESS, 3).await.unwrap();
    assert_eq!(answer().await, confirmed);
    db.choose_source(chosen, &choice).await.unwrap();
    assert_eq!(answer().await, chosen);
}
