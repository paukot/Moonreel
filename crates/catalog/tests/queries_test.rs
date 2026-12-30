// SPDX-License-Identifier: GPL-3.0-or-later

//! A list costs as many queries as it has parts, however many shows are on it. A test binary of
//! its own: the queries are counted for the whole process.

#![allow(clippy::unwrap_used)]

mod common;

use std::fmt::Debug;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use moonreel_catalog::{Catalog, RowId};
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::{Database, LibraryStatus, Position};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

use common::{World, stored_show};

/// The sizes of the lists, the list, its shows, their episodes, the source's lists, their names.
const LIBRARY: usize = 6;
/// The shows, their episodes, the source's lists, the planned shows, the names of all.
const LOCAL_HOME: usize = 5;
/// The shows and their episodes and the source's lists, then for the cards of all rows at once
/// the names, the files, the lists, the episodes on disk, and what is next: three again.
const ROWS: usize = 10;

/// Counts the lists' statements by what sqlx says of each one it has run.
struct Queries(Arc<AtomicUsize>);

struct Statement<'a>(&'a AtomicUsize);

impl Visit for Statement<'_> {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "summary" && value.starts_with("SELECT") {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn record_debug(&mut self, _: &Field, _: &dyn Debug) {}
}

impl Subscriber for Queries {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == "sqlx::query"
    }

    fn event(&self, event: &Event<'_>) {
        event.record(&mut Statement(&self.0));
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

/// Half of the shows are planned, half are watched and in the middle of an episode.
async fn add_shows(world: &World, ids: std::ops::Range<u32>) {
    let database = &world.database;
    let now = unix_now();
    for id in ids {
        let show = AnilistId(id);
        let stored = stored_show(show, &format!("Show {id}"));
        database.put_show(&stored, now).await.unwrap();
        let status = if id % 2 == 0 {
            let position = Position {
                seconds: 60.0,
                duration: Some(1_400.0),
                mode: Mode::Sub,
            };
            let episode = EpisodeNumber("1".into());
            let kept = database.put_position(show, &episode, position, now);
            kept.await.unwrap();
            LibraryStatus::Watching
        } else {
            LibraryStatus::Planning
        };
        let listed = database.set_library_status(show, status, now);
        listed.await.unwrap();
    }
}

/// What `list` costs. The database is opened for it alone: closing it waits for its threads,
/// which report a statement only after its rows have gone out.
async fn cost(
    world: &World,
    count: &AtomicUsize,
    list: impl AsyncFnOnce(&Catalog) -> usize,
) -> (usize, usize) {
    let file = world.folder.path().join("moonreel.db");
    let database = Database::open(&file).await.unwrap();
    let catalog = world.with(&database);
    count.store(0, Ordering::Relaxed);
    let shows = list(&catalog).await;
    database.close().await;
    (count.swap(0, Ordering::Relaxed), shows)
}

#[tokio::test]
async fn two_hundred_shows_cost_as_many_queries_as_two() {
    let count = Arc::new(AtomicUsize::new(0));
    tracing::subscriber::set_global_default(Queries(count.clone())).unwrap();
    let world = World::new().await;
    let library = async |catalog: &Catalog| {
        let list = catalog.library(LibraryStatus::Watching).await.unwrap();
        list.entries.len()
    };
    let local_home = async |catalog: &Catalog| {
        let home = catalog.local_home().await.unwrap();
        assert_eq!(home.continue_watching.len(), home.planned.len());
        assert!(home.planned.iter().all(|show| !show.title.is_empty()));
        home.planned.len()
    };
    let rows = async |catalog: &Catalog| {
        let rows = catalog.rows(&[RowId::Continue]).await.unwrap();
        rows[0].shows.len()
    };

    add_shows(&world, 1..3).await;
    assert_eq!(cost(&world, &count, library).await, (LIBRARY, 1));
    assert_eq!(cost(&world, &count, local_home).await, (LOCAL_HOME, 1));
    assert_eq!(cost(&world, &count, rows).await, (ROWS, 1));

    add_shows(&world, 3..201).await;
    assert_eq!(cost(&world, &count, library).await, (LIBRARY, 100));
    assert_eq!(cost(&world, &count, local_home).await, (LOCAL_HOME, 100));
    assert_eq!(cost(&world, &count, rows).await, (ROWS, 100));
}
