// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Mutex;
use std::time::Duration;

use moonreel_catalog::{CatalogError, MatchOutcome, Moves, ResultGuess};
use moonreel_common::ids::{AnilistId, SourceRef, SourceRefKind, SourceShow, WantedShow};
use moonreel_common::time::unix_now;
use moonreel_storage::StoredSource;
use serde_json::{Value, json};
use sqlx::ConnectOptions;
use sqlx::sqlite::SqliteConnectOptions;
use wiremock::ResponseTemplate;

use common::{World, fallback_result, media, stored_show, titled};

fn bridge_result(id: u32) -> SourceShow {
    SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge {
                token: format!("token-{id}"),
            },
        },
        title: "Any".into(),
        anilist_id: Some(AnilistId(id)),
        local_id: None,
        mal_id: None,
    }
}

/// The shows whose stored data changed.
#[derive(Default)]
struct Changed(Mutex<Vec<u32>>);

impl Moves for Changed {
    async fn moving(&self, _: WantedShow, _: AnilistId, _: Option<String>) {
        panic!("opening a result moves no session");
    }

    fn moved(&self, shows: &[AnilistId], replaced: Option<AnilistId>) {
        assert_eq!(replaced, None);
        self.0.lock().unwrap().extend(shows.iter().map(|id| id.0));
    }

    fn readdressed(&self, _: AnilistId, _: bool) {
        panic!("opening a result says nothing about an address");
    }

    fn corrected(&self, _: String) {
        panic!("opening a result corrects nothing");
    }
}

const SHOW: AnilistId = AnilistId(7);

async fn open(world: &World, result: &SourceShow, changed: &Changed) -> WantedShow {
    let guess = ResultGuess {
        anilist_id: SHOW,
        confidence: 7.0,
        tentative: true,
    };
    let open = world.catalog.open_result(result, guess, changed).await;
    open.unwrap()
}

fn page(shows: &[Value]) -> Value {
    json!({ "media": shows })
}

/// Stores the results as a search does.
async fn stored(world: &World, mut results: Vec<SourceShow>) -> Vec<SourceShow> {
    let addresses: Vec<_> = results.iter().map(|show| show.source_ref.clone()).collect();
    let ids = world.database.remember_unmatched(&addresses, 1).await;
    for (result, id) in results.iter_mut().zip(ids.unwrap()) {
        result.local_id = Some(id);
    }
    results
}

#[tokio::test]
async fn results_with_an_id_are_asked_about_in_one_request_and_then_kept() {
    let world = World::new().await;
    world
        .answers(json!({ "Page": page(&[media(2), media(1)]) }))
        .await;
    let results = [bridge_result(1), bridge_result(2), bridge_result(3)];

    let matched = world.catalog.match_results(&results).await;
    assert!(matched.complete);
    let ids: Vec<_> = matched.results.iter().map(|r| r.anilist_id).collect();
    assert_eq!(ids, [1, 2, 3].map(|id| Some(AnilistId(id))));
    let shown: Vec<_> = matched.results.iter().map(|r| r.show.is_some()).collect();
    // AniList does not have the third, which can be played all the same.
    assert_eq!(shown, [true, true, false]);
    assert!(
        matched
            .results
            .iter()
            .all(|result| result.outcome == MatchOutcome::Matched && result.confidence.is_none())
    );
    let queries = world.queries().await;
    assert_eq!(queries.len(), 1);
    assert_eq!(queries[0]["variables"]["ids"], json!([1, 2, 3]));

    // That AniList does not have the third is kept as well.
    let again = world.catalog.match_results(&results).await;
    assert!(again.complete && again.results[0].show.is_some());
    assert_eq!(world.queries().await.len(), 1);
}

#[tokio::test]
async fn an_adult_show_is_marked_and_nothing_of_it_stays() {
    let world = World::new().await;
    // Known from before AniList flagged it.
    let old = stored_show(AnilistId(2), "Old");
    world.database.put_show(&old, 1).await.unwrap();
    let mut adult = media(2);
    adult["isAdult"] = json!(true);
    world
        .answers(json!({ "Page": page(&[media(1), adult]) }))
        .await;
    let results = [bridge_result(1), bridge_result(2)];

    // The second time from memory, although a search has stored a stub since.
    for _ in 0..2 {
        let matched = world.catalog.match_results(&results).await;
        assert!(matched.complete);
        assert_eq!(matched.results[0].outcome, MatchOutcome::Matched);
        assert_eq!(matched.results[1].outcome, MatchOutcome::Hidden);
        assert_eq!(matched.results[1].show, None);
        let stub = world.database.show(AnilistId(2)).await.unwrap();
        assert!(stub.is_none_or(|row| row.fetched_at == 0));
        world.database.remember_shows(&results, 5).await.unwrap();
    }
    assert_eq!(world.queries().await.len(), 1);
}

/// They are known from then on, so no later search would come back to them.
#[tokio::test]
async fn every_flagged_show_is_removed_although_one_cannot_be() {
    let world = World::new().await;
    for id in [1, 2] {
        let old = stored_show(AnilistId(id), "Old");
        world.database.put_show(&old, 1).await.unwrap();
    }
    let file = world.folder.path().join("moonreel.db");
    let plain = SqliteConnectOptions::new().filename(file).connect().await;
    sqlx::raw_sql(
        "CREATE TRIGGER stays BEFORE DELETE ON shows WHEN old.anilist_id = 1
         BEGIN SELECT RAISE(ABORT, 'for the test'); END",
    )
    .execute(&mut plain.unwrap())
    .await
    .unwrap();
    let flagged = [1, 2].map(|id| {
        let mut show = media(id);
        show["isAdult"] = json!(true);
        show
    });
    world.answers(json!({ "Page": page(&flagged) })).await;

    let results = [bridge_result(1), bridge_result(2)];
    let matched = world.catalog.match_results(&results).await;

    assert!(matched.complete);
    let row = async |id| world.database.show(AnilistId(id)).await.unwrap();
    assert!(row(1).await.is_some());
    assert_eq!(row(2).await, None);
}

#[tokio::test]
async fn the_details_of_a_show_may_be_older_than_what_a_list_shows() {
    let world = World::new().await;
    world.answers(json!({ "Page": page(&[media(1)]) })).await;
    let known = stored_show(AnilistId(1), "Any");
    let two_days_ago = unix_now() - 2 * 24 * 3600;
    let database = &world.database;
    database.put_show(&known, two_days_ago).await.unwrap();

    for _ in 0..2 {
        let matched = world.catalog.match_results(&[bridge_result(1)]).await;
        assert!(matched.complete);
    }
    assert_eq!(world.queries().await.len(), 1);
    let row = database.show(AnilistId(1)).await.unwrap().unwrap();
    assert_eq!(
        row.fetched_at, two_days_ago,
        "the show page is due as before"
    );
}

#[tokio::test]
async fn titles_become_sure_tentative_or_no_matches() {
    let world = World::new().await;
    world
        .answers(json!({
            "q0": page(&[titled(8, "Tou no Hi Zoku"), titled(7, "Tou no Hi")]),
            "q1": page(&[titled(9, "Tou no Hi 2nd Season")]),
            "q2": page(&[titled(5, "Something Else")]),
        }))
        .await;
    let results = stored(
        &world,
        vec![
            fallback_result("tou", 1, "Tou no Hi"),
            fallback_result("tou", 2, "Tou no Hi Part 2"),
            fallback_result("tou", 3, "Unheard Of"),
            fallback_result("tou", 4, "Tou no Hi"),
        ],
    )
    .await;

    let matched = world.catalog.match_results(&results).await;
    let outcomes: Vec<_> = matched
        .results
        .iter()
        .map(|result| (result.outcome, result.anilist_id.map(|id| id.0)))
        .collect();
    assert_eq!(
        outcomes,
        [
            (MatchOutcome::Matched, Some(7)),
            (MatchOutcome::Tentative, Some(9)),
            (MatchOutcome::Unmatched, None),
            (MatchOutcome::Matched, Some(7)),
        ]
    );
    assert_eq!(matched.results[1].local_id, results[1].local_id);
    assert!(matched.complete);

    // An equal title is asked for once, and all of them again only much later.
    world.catalog.match_results(&results).await;
    let queries = world.queries().await;
    assert_eq!(queries.len(), 1);
    assert_eq!(
        queries[0]["variables"],
        json!({ "t0": "Tou no Hi", "t1": "Tou no Hi Part 2", "t2": "Unheard Of" })
    );
    // Showing a guess stores the show, but not that the address is its.
    assert!(world.database.show(AnilistId(7)).await.unwrap().is_some());
    let address = &results[0].source_ref;
    let row = world.database.source_by_address(address).await.unwrap();
    assert_eq!(row, None);
}

#[tokio::test]
async fn a_result_without_a_title_is_never_a_sure_match() {
    let world = World::new().await;
    world
        .answers(json!({ "q0": page(&[titled(7, "Tou no Hi")]) }))
        .await;
    // What stands for the title is what was searched for.
    let lone = SourceShow {
        title: "tou no hi".into(),
        ..fallback_result("tou no hi", 1, "")
    };
    let matched = world.catalog.match_results(&[lone]).await;
    assert_eq!(matched.results[0].outcome, MatchOutcome::Tentative);
}

#[tokio::test]
async fn many_titles_are_asked_for_in_parts() {
    let world = World::new().await;
    let pages = (0..10).map(|at| (format!("q{at}"), page(&[])));
    world.answers(Value::Object(pages.collect())).await;
    let results: Vec<_> = (1..=25)
        .map(|at| fallback_result("q", at, &format!("Show {at} of many")))
        .collect();

    assert!(!world.catalog.match_results(&results).await.complete);
    assert_eq!(world.queries().await.len(), 2);
    assert!(world.catalog.match_results(&results).await.complete);
    let queries = world.queries().await;
    assert_eq!(queries.len(), 3);
    assert_eq!(queries[2]["variables"].as_object().unwrap().len(), 5);
}

#[tokio::test]
async fn without_anilist_the_results_keep_their_ids() {
    let world = World::new().await;
    world.answers_with(ResponseTemplate::new(503)).await;
    let mut results = stored(&world, vec![fallback_result("q", 1, "Tou no Hi")]).await;
    results.push(bridge_result(4));

    let matched = world.catalog.match_results(&results).await;
    assert!(!matched.complete);
    // AniList is away, which is no pause it asks for.
    assert_eq!(matched.retry_after_s, None);
    let [by_title, by_id] = &matched.results[..] else {
        panic!("one answer for each result");
    };
    assert_eq!(by_title.outcome, MatchOutcome::Unmatched);
    assert_eq!(by_title.local_id, results[0].local_id);
    assert_eq!(by_id.anilist_id, Some(AnilistId(4)));
    assert_eq!(by_id.show, None);
}

#[tokio::test]
async fn while_anilist_wants_a_long_pause_nobody_waits_for_it() {
    let world = World::new().await;
    // The client itself would wait and ask again.
    let busy = ResponseTemplate::new(200)
        .set_body_json(json!({ "data": { "Page": page(&[]) } }))
        .insert_header("x-ratelimit-remaining", "0");
    world.answers_with(busy).await;
    world.catalog.match_results(&[bridge_result(1)]).await;

    let matched = world.catalog.match_results(&[bridge_result(2)]).await;
    assert!(!matched.complete);
    // For the page, to ask again when it is over.
    assert!(matches!(matched.retry_after_s, Some(51..=60)));
    let searched = world.catalog.search_metadata("tou no hi").await;
    assert!(matches!(searched, Err(CatalogError::RateLimited { seconds }) if seconds > 10));
    assert_eq!(world.queries().await.len(), 1);
}

/// The pause is asked for with the first of two answers.
#[tokio::test]
async fn a_long_pause_ends_a_wait_that_has_begun() {
    let world = World::new().await;
    let pages = (0..10).map(|at| (format!("q{at}"), page(&[])));
    let pages = Value::Object(pages.collect());
    let last = ResponseTemplate::new(200)
        .set_body_json(json!({ "data": pages }))
        .insert_header("x-ratelimit-remaining", "0");
    world.answers_with(last).await;
    let results: Vec<_> = (1..=15)
        .map(|at| fallback_result("q", at, &format!("Show {at} of many")))
        .collect();

    // Far less than the wait for AniList, and far more than a local answer needs.
    let matching = world.catalog.match_results(&results);
    let matched = tokio::time::timeout(Duration::from_secs(5), matching).await;
    assert!(!matched.unwrap().complete);
    assert_eq!(world.queries().await.len(), 1);
}

#[tokio::test]
async fn a_newer_search_ends_the_wait_of_an_older_one() {
    let world = World::new().await;
    let slow = ResponseTemplate::new(200)
        .set_body_json(json!({ "data": { "Page": page(&[media(1)]) } }))
        .set_delay(Duration::from_secs(3600));
    world.answers_with(slow).await;

    let old_results = [bridge_result(1)];
    let older = world.catalog.match_results(&old_results);
    let newer = async {
        // The older one is on its way by now.
        while world.queries().await.is_empty() {
            tokio::task::yield_now().await;
        }
        world.catalog.match_results(&[]).await
    };
    let (older, newer) = tokio::join!(older, newer);
    assert!(!older.complete && older.results[0].anilist_id.is_some());
    assert!(newer.complete && newer.results.is_empty());
}

#[tokio::test]
async fn a_match_is_kept_when_its_result_is_opened() {
    let world = World::new().await;
    let results = stored(
        &world,
        vec![
            fallback_result("tou", 1, "Tou no Hi"),
            fallback_result("tou no hi", 3, "Tou no Hi"),
            fallback_result("tou", 2, "Tou no Hi Zoku"),
            fallback_result("tou", 5, "Tou no Hi"),
        ],
    )
    .await;
    let known = WantedShow::Anilist(SHOW);
    let local = |at: usize| WantedShow::Local(results[at].local_id.unwrap());
    let changed = Changed::default();
    let source = async || {
        let source = world.database.source_of(SHOW, "made-up").await;
        source.unwrap().unwrap()
    };

    assert_eq!(open(&world, &results[0], &changed).await, known);
    assert!(source().await.is_guess() && source().await.needs_check);
    assert_eq!(source().await.confidence, Some(1.0));
    let first = Some(results[0].source_ref.clone());
    assert_eq!(source().await.fallback(), first);

    let database = &world.database;
    let confirmed = database.confirm_source(SHOW, &results[0].source_ref, None, 5);
    confirmed.await.unwrap();
    // Confirmed at its address, the show cannot be the one of another title, nor the other one
    // of its title in the same search.
    assert_eq!(open(&world, &results[2], &changed).await, local(2));
    assert_eq!(open(&world, &results[3], &changed).await, local(3));
    // Another search has found the same show.
    assert_eq!(open(&world, &results[1], &changed).await, known);
    assert_eq!(source().await.fallback(), first);
    // The resolve that confirmed it has removed the row of the result.
    let address = &results[0].source_ref;
    database.delete_unmatched(address).await.unwrap();
    assert_eq!(open(&world, &results[0], &changed).await, known);
    assert!(changed.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_address_that_is_settled_opens_its_show_whatever_the_guess() {
    let chosen = AnilistId(11);
    let result = fallback_result("tou", 1, "Tou no Hi");
    for by_the_user in [true, false] {
        let world = World::new().await;
        let results = stored(&world, vec![result.clone()]).await;
        let database = &world.database;
        if by_the_user {
            let source = StoredSource::chosen(chosen, &result, 1);
            database.choose_source(chosen, &source).await.unwrap();
        } else {
            let named = SourceShow {
                anilist_id: Some(chosen),
                ..result.clone()
            };
            database.remember_shows(&[named], 1).await.unwrap();
        }

        let show = open(&world, &results[0], &Changed::default()).await;
        assert_eq!(show, WantedShow::Anilist(chosen));
        assert_eq!(database.source_of(SHOW, "made-up").await.unwrap(), None);
    }
}

/// The script shows no title for a result that came alone.
#[tokio::test]
async fn two_results_without_a_title_are_not_one_show() {
    let world = World::new().await;
    let results = [("tou no hi", 1), ("tower tales", 1)];
    let results = results.map(|(query, at)| fallback_result(query, at, ""));
    let results = stored(&world, results.to_vec()).await;
    let choice = StoredSource::chosen(SHOW, &results[0], 1);
    world.database.choose_source(SHOW, &choice).await.unwrap();

    let show = open(&world, &results[1], &Changed::default()).await;
    assert_eq!(show, WantedShow::Local(results[1].local_id.unwrap()));
}

/// The engine keeps episode lists by show, so it has to hear of another address.
#[tokio::test]
async fn another_result_with_the_same_guess_is_a_change_of_the_show() {
    let world = World::new().await;
    let results = stored(
        &world,
        vec![
            fallback_result("tou", 1, "Tou no Hi"),
            fallback_result("tou", 2, "Tou no Hi Part 2"),
        ],
    )
    .await;
    let changed = Changed::default();
    open(&world, &results[0], &changed).await;
    open(&world, &results[0], &changed).await;
    assert!(changed.0.lock().unwrap().is_empty());
    open(&world, &results[1], &changed).await;
    assert_eq!(*changed.0.lock().unwrap(), [SHOW.0]);
}

#[tokio::test]
async fn a_search_for_an_entry_keeps_anilists_order() {
    let world = World::new().await;
    world
        .answers(json!({ "q0": page(&[titled(9, "B"), titled(4, "A")]) }))
        .await;
    let found = world.catalog.search_metadata("  tou no hi ").await.unwrap();
    let ids: Vec<_> = found.iter().map(|show| show.data.anilist_id.0).collect();
    assert_eq!(ids, [9, 4]);
    assert_eq!(world.queries().await[0]["variables"]["t0"], "tou no hi");
    assert!(world.database.show(AnilistId(4)).await.unwrap().is_some());

    assert!(world.catalog.search_metadata(" ").await.unwrap().is_empty());
    assert_eq!(world.queries().await.len(), 1);
}
