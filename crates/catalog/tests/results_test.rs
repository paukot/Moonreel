// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

mod common;

use moonreel_common::ids::AnilistId;
use serde_json::{Value, json};

use common::{World, titled};

fn page(shows: &[Value]) -> Value {
    json!({ "media": shows })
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
