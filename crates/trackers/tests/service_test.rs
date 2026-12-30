// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

//! When the service sends and reads what, by a paused clock. The time goes on only where a test
//! says so, and a test waits for what the service tells.

mod common;

use std::sync::Arc;
use std::time::Duration;

use moonreel_common::ids::AnilistId;
use moonreel_storage::settings::{SettingsDefaults, SettingsStore};
use moonreel_storage::{
    Database, LibraryStatus, OutboxAction, TrackerAccount, TrackerAccountStatus, TrackerKind,
};
use moonreel_trackers::identifiers::Identifiers;
use moonreel_trackers::secrets::MemoryTokenStore;
use moonreel_trackers::service::{
    ServiceEvent, ServiceParts, SyncStep, TrackerService, TrackerSync,
};
use moonreel_trackers::{ConflictChoice, ListComparison, TrackerError};
use serde_json::json;
use tempfile::TempDir;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;

use common::{FakeLookup, FakeTracker, StillClock, database, keep, link, link_of, remote};

const ANILIST: TrackerKind = TrackerKind::Anilist;
const MAL: TrackerKind = TrackerKind::Mal;
const SHOW: AnilistId = AnilistId(5);
/// When a test begins.
const START: i64 = 10_000;
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;

struct World {
    service: Arc<TrackerService>,
    events: UnboundedReceiver<ServiceEvent>,
    anilist: Arc<FakeTracker>,
    db: Database,
    settings: Arc<SettingsStore>,
    began: Instant,
    _folder: TempDir,
    _still: StillClock,
}

impl World {
    /// An AniList account, and nobody asked yet.
    async fn new(anilist: FakeTracker) -> Self {
        let still = StillClock::new();
        let (folder, db) = database(&[ANILIST]).await;
        let defaults = SettingsDefaults { pre_release: false };
        let settings = SettingsStore::load(db.clone(), defaults).await.unwrap();
        let settings = Arc::new(settings);
        let anilist = Arc::new(anilist);
        let began = Instant::now();
        let (service, events) = TrackerService::new(ServiceParts {
            database: db.clone(),
            settings: settings.clone(),
            anilist: anilist.clone(),
            mal: Arc::new(FakeTracker::new(MAL, vec![])),
            tokens: Arc::new(MemoryTokenStore::default()),
            lookup: Arc::new(FakeLookup::default()),
            identifiers: Identifiers {
                anilist: Some("built in"),
                anilist_paste: Some("built in, to paste"),
                mal: None,
            },
            now: Box::new(move || at(began)),
        });
        Self {
            service: Arc::new(service),
            events,
            anilist,
            db,
            settings,
            began,
            _folder: folder,
            _still: still,
        }
    }

    /// The same with the first sync behind it.
    async fn running(anilist: FakeTracker) -> Self {
        let mut world = Self::new(anilist).await;
        world.run().await;
        pass(20).await;
        world.finished().await;
        world
    }

    async fn sign_in(&self, user: &str) -> TrackerAccount {
        self.service.begin_login(ANILIST, None).unwrap();
        self.service.finish_login(ANILIST, user).await.unwrap()
    }

    async fn run(&self) {
        let service = self.service.clone();
        tokio::spawn(async move { service.run().await });
        // It counts from when it is first polled.
        tokio::task::yield_now().await;
    }

    fn now(&self) -> i64 {
        at(self.began)
    }

    /// Changes the show here now and says so.
    async fn watch(&self, progress: u32) {
        keep(
            &self.db,
            SHOW.0,
            LibraryStatus::Watching,
            progress,
            self.now(),
        )
        .await;
        self.service.changed(&[SHOW]).await.unwrap();
    }

    async fn next(&mut self) -> ServiceEvent {
        self.events.recv().await.unwrap()
    }

    async fn until(&mut self, step: impl Fn(&SyncStep) -> bool) {
        loop {
            if let ServiceEvent::Sync(TrackerSync {
                tracker,
                step: said,
            }) = self.next().await
                && tracker == ANILIST
                && step(&said)
            {
                return;
            }
        }
    }

    async fn finished(&mut self) {
        self.until(|step| matches!(step, SyncStep::Finished { .. }))
            .await;
    }

    /// Until something else waits, or nothing any more.
    async fn queue(&mut self) {
        self.until(|step| *step == SyncStep::Queue).await;
    }
}

fn at(began: Instant) -> i64 {
    START + i64::try_from(began.elapsed().as_secs()).unwrap()
}

/// A timer is kept to the millisecond, and one that ends just then has to have ended.
async fn pass(seconds: u64) {
    tokio::time::advance(Duration::from_millis(seconds * 1000 + 1)).await;
}

fn away() -> TrackerError {
    TrackerError::Network("away".into())
}

#[tokio::test(start_paused = true)]
async fn the_first_sync_comes_twenty_seconds_after_the_start_and_the_next_by_the_interval() {
    let mut world = World::new(FakeTracker::new(ANILIST, vec![])).await;
    world.run().await;

    pass(19).await;
    assert!(world.anilist.pulls().is_empty());
    pass(1).await;
    world.finished().await;
    assert_eq!(world.anilist.pulls(), [None]);

    // Every half an hour, and a list without entries has nothing older than all of time.
    pass(30 * MINUTE).await;
    world.finished().await;
    assert_eq!(world.anilist.pulls(), [None, Some(0)]);
}

#[tokio::test(start_paused = true)]
async fn quick_changes_of_a_show_go_out_as_one() {
    let mut world = World::running(FakeTracker::new(ANILIST, vec![])).await;

    for progress in 1..=3 {
        world.watch(progress).await;
        world.queue().await;
        pass(5).await;
    }
    // Ten seconds after the first change and five after the last.
    assert!(world.anilist.upserts().is_empty());
    let row = world.db.outbox_row(ANILIST, SHOW).await.unwrap().unwrap();
    assert_eq!(row.due_at, Some(world.now() + 5));
    pass(5).await;
    world.queue().await;

    let upserts = world.anilist.upserts();
    assert_eq!(upserts.len(), 1);
    assert_eq!(upserts[0].1.progress, 3);
    assert!(world.db.outbox(ANILIST).await.unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_change_that_fails_is_tried_again_ever_later_and_then_given_up() {
    let mut world = World::running(FakeTracker::new(ANILIST, vec![])).await;
    // No sync comes in between and takes the change along.
    world.anilist.set_away(Some(away));
    world.watch(1).await;
    world.queue().await;

    let day = 24 * HOUR;
    let waits = [MINUTE, 5 * MINUTE, 30 * MINUTE, 2 * HOUR]
        .into_iter()
        .chain([day; 7]);
    let mut wait = 10;
    for (failed, next) in (1..).zip(waits) {
        pass(wait).await;
        world.queue().await;
        let row = world.db.outbox_row(ANILIST, SHOW).await.unwrap().unwrap();
        assert_eq!(row.attempts, failed);
        assert_eq!(row.error.as_deref(), Some("tracker.network"));
        let next = i64::try_from(next).unwrap();
        assert_eq!(
            row.due_at,
            Some(world.now() + next),
            "after failure {failed}"
        );
        wait = u64::try_from(next).unwrap();
    }
    pass(wait).await;
    world.queue().await;
    let row = world.db.outbox_row(ANILIST, SHOW).await.unwrap().unwrap();
    assert_eq!((row.attempts, row.due_at), (12, None));

    // The user asks for it, and the tracker is back.
    world.anilist.set_away(None);
    world.service.retry(ANILIST).await.unwrap();
    while world.db.outbox_row(ANILIST, SHOW).await.unwrap().is_some() {
        world.queue().await;
    }
    assert_eq!(world.anilist.upserts().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_tracker_out_of_reach_is_asked_once_for_all_that_waits() {
    let mut world = World::running(FakeTracker::new(ANILIST, vec![])).await;
    world.anilist.set_away(Some(away));
    let ids = [AnilistId(5), AnilistId(6), AnilistId(7)];
    for id in ids {
        keep(&world.db, id.0, LibraryStatus::Watching, 1, world.now()).await;
    }
    world.service.changed(&ids).await.unwrap();
    world.queue().await;
    pass(10).await;
    world.queue().await;

    assert_eq!(world.anilist.reads(), 1);
    let rows = world.db.outbox(ANILIST).await.unwrap();
    assert_eq!(
        rows.iter().map(|row| row.attempts).collect::<Vec<_>>(),
        [1; 3]
    );
}

#[tokio::test(start_paused = true)]
async fn a_sign_in_that_ended_stops_the_sending_and_keeps_what_waits() {
    let mut world = World::running(FakeTracker::new(ANILIST, vec![])).await;
    world
        .anilist
        .set_away(Some(|| TrackerError::AuthExpired("over".into())));
    world.watch(1).await;
    world.queue().await;
    pass(10).await;
    world.queue().await;

    let account = world
        .db
        .tracker_account_get(ANILIST)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(account.status, TrackerAccountStatus::NeedsAuth);
    let row = world.db.outbox_row(ANILIST, SHOW).await.unwrap().unwrap();
    assert_eq!((row.attempts, row.error), (0, None));

    // The same user is back.
    world.anilist.set_away(None);
    let account = world.sign_in("42").await;
    assert!(account.last_synced_at.is_some());
    assert_eq!(world.db.outbox(ANILIST).await.unwrap().len(), 1);
    // Another one has another list.
    let account = world.sign_in("43").await;
    assert_eq!(account.last_synced_at, None);
    assert!(world.db.outbox(ANILIST).await.unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_client_that_the_tracker_took_back_stops_the_sending_too() {
    let mut world = World::running(FakeTracker::new(ANILIST, vec![])).await;
    world
        .anilist
        .set_away(Some(|| TrackerError::ClientRevoked("over".into())));
    world.watch(1).await;
    world.queue().await;
    pass(10).await;
    world.queue().await;

    let account = world.db.tracker_account_get(ANILIST).await.unwrap();
    assert_eq!(account.unwrap().status, TrackerAccountStatus::ClientRevoked);
    let row = world.db.outbox_row(ANILIST, SHOW).await.unwrap().unwrap();
    assert_eq!((row.attempts, row.error), (0, None));
}

#[tokio::test(start_paused = true)]
async fn only_watching_asks_for_the_setting() {
    let world = World::new(FakeTracker::new(ANILIST, vec![])).await;
    let off = json!(false);
    world
        .settings
        .set("trackers.push_on_watch", &off)
        .await
        .unwrap();
    keep(&world.db, 5, LibraryStatus::Watching, 1, START).await;

    world.service.watched(SHOW).await.unwrap();
    assert!(world.db.outbox(ANILIST).await.unwrap().is_empty());
    world.service.many_changed().await.unwrap();
    assert_eq!(world.db.outbox(ANILIST).await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_change_that_the_tracker_has_already_is_not_queued() {
    let world = World::new(FakeTracker::new(ANILIST, vec![])).await;
    keep(&world.db, 5, LibraryStatus::Watching, 1, START).await;
    let entry = remote(ANILIST, 5, LibraryStatus::Watching, 1, None);
    link(&world.db, ANILIST, 5, &entry, START).await;

    // A position was saved.
    world.service.watched(SHOW).await.unwrap();

    assert!(world.db.outbox(ANILIST).await.unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_removed_show_leaves_the_tracker_only_when_asked_to() {
    let entries = [5, 6].map(|id| remote(ANILIST, id, LibraryStatus::Watching, 1, None));
    let mut world = World::running(FakeTracker::new(ANILIST, entries.to_vec())).await;
    for id in [5, 6] {
        let id = AnilistId(id);
        world.db.remove_from_library(id, false).await.unwrap();
        world.service.removed(id, id == SHOW).await.unwrap();
    }
    assert!(link_of(&world.db, ANILIST, 6).await.unwrap().local_removed);
    let rows = world.db.outbox(ANILIST).await.unwrap();
    assert_eq!((rows.len(), rows[0].action), (1, OutboxAction::Delete));
    world.queue().await;

    pass(10).await;
    world.queue().await;

    let deletes = world.anilist.deletes();
    assert_eq!(deletes, [("5".to_string(), Some("e5".to_string()))]);
    assert!(world.db.outbox(ANILIST).await.unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn signing_out_ends_the_sync_that_runs() {
    let mut tracker = FakeTracker::new(ANILIST, vec![]);
    tracker.hangs = true;
    let mut world = World::new(tracker).await;
    let service = world.service.clone();
    let sync = tokio::spawn(async move { service.sync_now(ANILIST).await });
    world.until(|step| *step == SyncStep::Started).await;
    while world.anilist.pulls().is_empty() {
        tokio::task::yield_now().await;
    }
    assert!(world.service.state().await.unwrap()[0].running);

    world.service.disconnect(ANILIST).await.unwrap();

    let ended = sync.await.unwrap();
    assert!(matches!(ended, Err(TrackerError::AuthExpired(_))));
    assert!(world.service.state().await.unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_failed_sync_is_told_and_forgotten_with_the_next() {
    let mut world = World::new(FakeTracker::new(ANILIST, vec![])).await;
    world.anilist.set_away(Some(away));
    world.service.sync_now(ANILIST).await.unwrap_err();
    world
        .until(|step| {
            matches!(step, SyncStep::Finished { report: None, error: Some(error) }
                if error.code == "tracker.network")
        })
        .await;
    let error = |state: Vec<moonreel_trackers::service::TrackerState>| state[0].error.clone();
    assert!(error(world.service.state().await.unwrap()).is_some());

    world.anilist.set_away(None);
    world.service.sync_now(ANILIST).await.unwrap();

    assert!(error(world.service.state().await.unwrap()).is_none());
}

#[tokio::test(start_paused = true)]
async fn a_settled_conflict_that_changed_the_entry_is_told() {
    let entry = remote(ANILIST, 5, LibraryStatus::Paused, 3, None);
    let mut world = World::new(FakeTracker::new(ANILIST, vec![entry])).await;
    keep(&world.db, 5, LibraryStatus::Dropped, 3, START).await;
    world.service.sync_now(ANILIST).await.unwrap();
    let conflict = world.db.sync_conflicts_list().await.unwrap().remove(0);
    while !matches!(world.next().await, ServiceEvent::Conflict(told) if told.anilist_id == SHOW) {}

    let choice = ConflictChoice::Remote;
    world.service.resolve(conflict.id, choice).await.unwrap();
    // Asked twice, it is settled.
    world.service.resolve(conflict.id, choice).await.unwrap();

    while world.next().await != ServiceEvent::LibraryChanged(Some(SHOW)) {}
    let entry = world.db.library_entry(SHOW).await.unwrap().unwrap();
    assert_eq!(entry.status, LibraryStatus::Paused);
}

#[tokio::test(start_paused = true)]
async fn nothing_is_synced_before_the_user_has_seen_what_a_sync_would_do() {
    let theirs = vec![
        remote(ANILIST, 5, LibraryStatus::Watching, 3, None),
        remote(ANILIST, 6, LibraryStatus::Completed, 12, None),
        remote(ANILIST, 7, LibraryStatus::Watching, 1, None),
        remote(ANILIST, 8, LibraryStatus::Planning, 0, None),
    ];
    let mut world = World::new(FakeTracker::new(ANILIST, theirs)).await;
    keep(&world.db, 5, LibraryStatus::Watching, 1, START).await;
    keep(&world.db, 6, LibraryStatus::Completed, 12, START).await;
    keep(&world.db, 9, LibraryStatus::Planning, 0, START).await;
    world.sign_in("another").await;
    world.run().await;
    pass(HOUR).await;
    world.watch(2).await;
    assert_eq!(world.anilist.pulls(), []);

    let comparison = world.service.compare(ANILIST).await.unwrap();

    assert_eq!(
        comparison,
        ListComparison {
            only_here: 1,
            only_there: 2,
            equal: 1,
            different: 1,
            unmatched: 0,
        }
    );
    assert_eq!(world.anilist.upserts(), []);
    assert!(world.db.outbox(ANILIST).await.unwrap().is_empty());

    // From the first sync on, it goes by itself.
    world.service.sync_now(ANILIST).await.unwrap();
    world.finished().await;
    assert_eq!(world.anilist.deletes(), []);
    let pulls = world.anilist.pulls().len();
    pass(HOUR).await;
    world.finished().await;
    assert!(world.anilist.pulls().len() > pulls);
}

#[tokio::test(start_paused = true)]
async fn a_client_of_the_users_own_comes_before_the_one_built_in() {
    let world = World::new(FakeTracker::new(ANILIST, vec![])).await;

    let login = world.service.begin_login(ANILIST, None).unwrap();
    assert_eq!(login.authorize_url, "built in");
    assert_eq!(login.paste_url.as_deref(), Some("built in, to paste"));

    let id = json!("1234");
    let settings = &world.settings;
    settings
        .set("trackers.anilist_client_id", &id)
        .await
        .unwrap();
    let login = world.service.begin_login(ANILIST, None).unwrap();
    assert_eq!(login.authorize_url, "1234");
    assert_eq!(login.paste_url, None);

    let without = world.service.begin_login(MAL, None);
    assert!(matches!(without, Err(TrackerError::NotConfigured(_))));
}

#[tokio::test(start_paused = true)]
async fn a_conflict_and_a_sign_in_wait_for_the_sync_that_runs() {
    let mut tracker = FakeTracker::new(ANILIST, vec![]);
    tracker.hangs = true;
    let mut world = World::new(tracker).await;
    let detail = moonreel_storage::SyncConflictKind::RemoteDeleted;
    world
        .db
        .sync_conflict_upsert(ANILIST, SHOW, detail, "{}", None, START)
        .await
        .unwrap();
    let conflict = world.db.sync_conflicts_list().await.unwrap().remove(0);
    let service = world.service.clone();
    let sync = tokio::spawn(async move { service.sync_now(ANILIST).await });
    world.until(|step| *step == SyncStep::Started).await;

    let service = world.service.clone();
    world.service.begin_login(ANILIST, None).unwrap();
    let db = world.db.clone();
    let mut waiting = std::pin::pin!(async {
        tokio::join!(
            service.resolve(conflict.id, ConflictChoice::Remote),
            service.finish_login(ANILIST, "42"),
        )
    });
    tokio::select! {
        biased;
        _ = &mut waiting => panic!("nobody waited"),
        // Many times the questions that either would have asked by then.
        () = async {
            for _ in 0..100 {
                assert_eq!(db.sync_conflicts_list().await.unwrap().len(), 1);
            }
        } => {}
    }
    sync.abort();
    let (resolved, signed_in) = waiting.await;
    resolved.unwrap();
    signed_in.unwrap();
    assert!(world.db.sync_conflicts_list().await.unwrap().is_empty());
}
