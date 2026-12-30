// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Every detail of an entry that is synced, changed on either side and on both.

mod common;

use moonreel_common::ids::AnilistId;
use moonreel_storage::settings::TitleLanguage;
use moonreel_storage::{
    AccountLook, Database, EntryDetails, LibraryEntry, LibraryPatch, LibraryStatus, ScoreFormat,
    TrackerKind,
};
use moonreel_trackers::orchestrator::Pull;
use moonreel_trackers::{ConflictChoice, ListOptions, RemoteEntry};

use common::{
    Desk, FakeLookup, FakeTracker, change, database, keep, know_show, link, link_of, nothing_said,
    remote, sync_all,
};

const ANILIST: TrackerKind = TrackerKind::Anilist;
const MAL: TrackerKind = TrackerKind::Mal;
const SHOW: u32 = 5;
const MAL_SHOW: u32 = 105;

/// One detail: how the user sets it here, what the tracker then holds, and which have it.
struct Detail {
    name: &'static str,
    here: LibraryPatch,
    there: EntryDetails,
    on: &'static [TrackerKind],
}

fn details() -> Vec<Detail> {
    let patch = LibraryPatch::default;
    let said = EntryDetails::default;
    let both: &[TrackerKind] = &[ANILIST, MAL];
    vec![
        Detail {
            name: "started_on",
            here: LibraryPatch {
                started_on: Some(Some("2026-01-05".into())),
                ..patch()
            },
            there: EntryDetails {
                started_on: Some("2026-01-05".into()),
                ..said()
            },
            on: both,
        },
        Detail {
            name: "finished_on",
            here: LibraryPatch {
                finished_on: Some(Some("2026-02-07".into())),
                ..patch()
            },
            there: EntryDetails {
                finished_on: Some("2026-02-07".into()),
                ..said()
            },
            on: both,
        },
        Detail {
            name: "rewatches",
            here: LibraryPatch {
                rewatches: Some(2),
                ..patch()
            },
            there: EntryDetails {
                rewatches: Some(2),
                ..said()
            },
            on: both,
        },
        Detail {
            name: "notes",
            here: LibraryPatch {
                notes: Some(Some("Again in winter".into())),
                ..patch()
            },
            there: EntryDetails {
                notes: Some("Again in winter".into()),
                ..said()
            },
            on: both,
        },
        Detail {
            name: "private",
            here: LibraryPatch {
                private: Some(true),
                ..patch()
            },
            there: EntryDetails {
                private: Some(true),
                ..said()
            },
            on: &[ANILIST],
        },
        Detail {
            name: "hidden_from_status_lists",
            here: LibraryPatch {
                hidden_from_status_lists: Some(true),
                ..patch()
            },
            there: EntryDetails {
                hidden_from_status_lists: Some(true),
                ..said()
            },
            on: &[ANILIST],
        },
        Detail {
            name: "priority",
            here: LibraryPatch {
                priority: Some(2),
                ..patch()
            },
            there: EntryDetails {
                priority: Some(2),
                ..said()
            },
            on: both,
        },
        Detail {
            name: "tags",
            here: LibraryPatch {
                tags: Some(vec!["cosy".into()]),
                ..patch()
            },
            there: EntryDetails {
                tags: Some(vec!["cosy".into()]),
                ..said()
            },
            on: &[MAL],
        },
        Detail {
            name: "collections",
            here: LibraryPatch {
                collections: Some(vec!["Winter".into()]),
                ..patch()
            },
            there: EntryDetails {
                collections: Some(vec!["Winter".into()]),
                ..said()
            },
            on: &[ANILIST],
        },
    ]
}

/// A show in step on both sides, with nothing but a status.
async fn in_step(tracker: TrackerKind) -> (tempfile::TempDir, Database, RemoteEntry) {
    let (folder, db) = database(&[tracker]).await;
    know_show(&db, SHOW, MAL_SHOW).await;
    keep(&db, SHOW, LibraryStatus::Planning, 0, 100).await;
    let media_id = match tracker {
        ANILIST => SHOW,
        MAL => MAL_SHOW,
    };
    let mut entry = remote(tracker, media_id, LibraryStatus::Planning, 0, None);
    entry.details = of_tracker(tracker, nothing_said());
    link(&db, tracker, SHOW, &entry, 100).await;
    (folder, db, entry)
}

/// Without what the tracker has no place for.
fn of_tracker(tracker: TrackerKind, said: EntryDetails) -> EntryDetails {
    match tracker {
        ANILIST => EntryDetails { tags: None, ..said },
        MAL => EntryDetails {
            private: None,
            hidden_from_status_lists: None,
            collections: None,
            ..said
        },
    }
}

/// What an entry says with `more` in place of what it said.
fn with(entry: &RemoteEntry, more: &EntryDetails) -> RemoteEntry {
    let said = entry.details.clone();
    let more = more.clone();
    RemoteEntry {
        details: EntryDetails {
            started_on: more.started_on.or(said.started_on),
            finished_on: more.finished_on.or(said.finished_on),
            rewatches: more.rewatches.or(said.rewatches),
            notes: more.notes.or(said.notes),
            private: more.private.or(said.private),
            hidden_from_status_lists: more
                .hidden_from_status_lists
                .or(said.hidden_from_status_lists),
            priority: more.priority.or(said.priority),
            tags: more.tags.or(said.tags),
            collections: more.collections.or(said.collections),
            advanced_scores: None,
        },
        ..entry.clone()
    }
}

async fn here(db: &Database) -> LibraryEntry {
    let entry = db.library_entry(AnilistId(SHOW)).await.unwrap().unwrap();
    LibraryEntry {
        updated_at: 0,
        ..entry
    }
}

fn with_lists(client: &FakeTracker, names: &[&str]) {
    *client.options.lock().unwrap() = Some(ListOptions {
        look: AccountLook {
            score_format: Some(ScoreFormat::Stars),
            title_language: Some(TitleLanguage::Native),
            unread: 3,
            ..AccountLook::default()
        },
        custom_lists: names.iter().map(|name| (*name).to_owned()).collect(),
    });
}

#[tokio::test]
async fn a_change_here_is_sent_and_nothing_else_with_it() {
    for tracker in [ANILIST, MAL] {
        for detail in details() {
            let (_folder, db, entry) = in_step(tracker).await;
            change(&db, SHOW, detail.here, 200).await;
            let client = FakeTracker::new(tracker, vec![entry]);
            if tracker == ANILIST {
                with_lists(&client, &[]);
            }

            let report = sync_all(&db, &client, true).await;
            sync_all(&db, &client, true).await;

            let on = detail.on.contains(&tracker);
            let sent: Vec<_> = client.upserts().into_iter().map(|(_, sent)| sent).collect();
            assert_eq!(report.pushed, u32::from(on), "{} {tracker:?}", detail.name);
            assert_eq!(sent.len(), usize::from(on), "{} {tracker:?}", detail.name);
            assert!(sent.iter().all(|sent| sent.details == detail.there));
        }
    }
}

#[tokio::test]
async fn a_change_there_is_taken_over() {
    for tracker in [ANILIST, MAL] {
        for detail in details() {
            if !detail.on.contains(&tracker) {
                continue;
            }
            // What the user would have made of it.
            let (_folder, wanted, _) = in_step(tracker).await;
            change(&wanted, SHOW, detail.here, 200).await;
            let (_folder, db, entry) = in_step(tracker).await;
            let client = FakeTracker::new(tracker, vec![with(&entry, &detail.there)]);

            let report = sync_all(&db, &client, true).await;

            assert_eq!(report.pulled, 1, "{} {tracker:?}", detail.name);
            assert!(client.upserts().is_empty());
            assert_eq!(here(&db).await, here(&wanted).await);
        }
    }
}

#[tokio::test]
async fn different_changes_of_one_detail_ask_the_user_and_show_both() {
    let (_folder, db, entry) = in_step(MAL).await;
    let note = |text: &str| LibraryPatch {
        notes: Some(Some(text.into())),
        ..LibraryPatch::default()
    };
    change(&db, SHOW, note("Again in winter"), 200).await;
    let there = EntryDetails {
        notes: Some("Never again".into()),
        ..EntryDetails::default()
    };
    let client = FakeTracker::new(MAL, vec![with(&entry, &there)]);

    let report = sync_all(&db, &client, true).await;

    assert_eq!(report.conflicts, 1);
    let conflict = db.sync_conflicts_list().await.unwrap().remove(0);
    assert!(conflict.local_json.contains("Again in winter"));
    assert!(conflict.remote_json.unwrap().contains("Never again"));

    let lookup = FakeLookup::default();
    let desk = Desk::new(&db, &client, &lookup);
    desk.resolve(ConflictChoice::Local).await.unwrap();
    let sent = client.upserts().remove(0).1;
    assert_eq!(sent.details.notes.as_deref(), Some("Again in winter"));
    let link = link_of(&db, MAL, SHOW).await.unwrap();
    let said = link.remote_details.unwrap();
    assert_eq!(said.notes.as_deref(), Some("Again in winter"));
}

#[tokio::test]
async fn notes_stay_on_this_computer_until_the_user_wants_them_sent() {
    let (_folder, db, mut entry) = in_step(ANILIST).await;
    let note = LibraryPatch {
        notes: Some(Some("Mine".into())),
        rewatches: Some(1),
        ..LibraryPatch::default()
    };
    change(&db, SHOW, note, 200).await;
    entry.details.notes = Some("Theirs".into());
    let client = FakeTracker::new(ANILIST, vec![entry]);
    let lookup = FakeLookup::default();
    let desk = Desk {
        sync_notes: false,
        ..Desk::new(&db, &client, &lookup)
    };

    desk.sync(Pull::Whole).await.unwrap();

    let sent = client.upserts().remove(0).1;
    assert_eq!(
        (sent.details.rewatches, sent.details.notes),
        (Some(1), None)
    );
    assert_eq!(here(&db).await.notes.as_deref(), Some("Mine"));

    // Once they are, two notes that nobody compared before are for the user to choose from.
    assert_eq!(sync_all(&db, &client, true).await.conflicts, 1);
}

#[tokio::test]
async fn names_that_were_added_and_taken_away_on_both_sides_come_together() {
    let (_folder, db, mut entry) = in_step(ANILIST).await;
    let names = |names: &[&str]| -> Vec<String> { names.iter().map(|&name| name.into()).collect() };
    entry.details.collections = Some(names(&["Old", "Older"]));
    link(&db, ANILIST, SHOW, &entry, 100).await;
    let mine = LibraryPatch {
        collections: Some(names(&["Mine", "Old"])),
        ..LibraryPatch::default()
    };
    entry.details.collections = Some(names(&["Older", "Theirs"]));
    let client = FakeTracker::new(ANILIST, vec![entry]);
    with_lists(&client, &["Old", "Older", "Theirs"]);
    db.collections_on_anilist(&names(&["Old", "Older"]), 100)
        .await
        .unwrap();
    change(&db, SHOW, mine, 200).await;

    let report = sync_all(&db, &client, true).await;

    assert_eq!(report.merged, 1);
    assert_eq!(here(&db).await.collections, ["Mine", "Theirs"]);
    let sent = client.upserts().remove(0).1;
    assert_eq!(sent.details.collections, Some(names(&["Mine", "Theirs"])));
    // The list was made first.
    let lists = client.options.lock().unwrap().clone().unwrap().custom_lists;
    assert!(lists.contains(&"Mine".into()));
    let all = db.collections().await.unwrap();
    assert!(all.iter().all(|one| one.on_anilist));
    let account = db.tracker_account_get(ANILIST).await.unwrap().unwrap();
    assert_eq!(account.score_format, Some(ScoreFormat::Stars));
    assert_eq!(account.title_language, Some(TitleLanguage::Native));
    assert_eq!(account.unread, 3);
}

#[tokio::test]
async fn a_date_that_the_tracker_does_not_take_stays_here_and_is_sent_once() {
    let (_folder, db, entry) = in_step(MAL).await;
    change(&db, SHOW, details().remove(0).here, 200).await;
    // The answer to the push had no date.
    link(&db, MAL, SHOW, &entry, 200).await;
    let client = FakeTracker::new(MAL, vec![entry]);

    sync_all(&db, &client, true).await;

    assert!(client.upserts().is_empty());
    assert_eq!(here(&db).await.started_on.as_deref(), Some("2026-01-05"));
}

#[tokio::test]
async fn dates_that_are_compared_for_the_first_time_become_the_earlier_one() {
    let (_folder, db, mut entry) = in_step(ANILIST).await;
    change(&db, SHOW, details().remove(0).here, 100).await;
    let mut before = link_of(&db, ANILIST, SHOW).await.unwrap();
    before.remote_details = None;
    db.tracker_link_upsert(&before).await.unwrap();
    entry.details.started_on = Some("2026-01-06".into());
    let client = FakeTracker::new(ANILIST, vec![entry]);

    let report = sync_all(&db, &client, true).await;

    assert_eq!((report.pushed, report.conflicts), (1, 0));
    let sent = client.upserts().remove(0).1;
    assert_eq!(sent.details.started_on.as_deref(), Some("2026-01-05"));
}
