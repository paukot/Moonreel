// SPDX-License-Identifier: GPL-3.0-or-later

//! The one place that talks to the trackers: it decides when a change goes out and when a list
//! is read, and does one thing at a time for each tracker (docs/08-metadata-and-trackers.md,
//! Sync).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use moonreel_common::error::CommandError;
use moonreel_common::ids::AnilistId;
use moonreel_storage::settings::SettingsStore;
use moonreel_storage::{
    Database, LibraryStatus, OutboxAction, OutboxRow, TrackerAccount, TrackerAccountStatus,
    TrackerKind,
};
use serde::Serialize;
use tokio::sync::{Notify, mpsc};
use ts_rs::TS;

use crate::identifiers::Identifiers;
use crate::orchestrator::{Pull, Step, Syncing, has_news, mark_removed_here};
use crate::outbox::HOLD_S;
use crate::secrets::{TokenStore, delete_tokens_async};
use crate::sign_in::{Answer, PendingLogins};
use crate::{
    Client, ConflictChoice, ListComparison, LoginStart, MalIdLookup, SyncReport, Tracker,
    TrackerError,
};

/// The first sync leaves the start of the app alone.
const FIRST_SYNC_AFTER_S: i64 = 20;
/// How often the wall clock is read while there is nothing to do: a timer does not count the
/// time the computer slept.
const LOOK_AGAIN: Duration = Duration::from_secs(60);

pub struct ServiceParts {
    pub database: Database,
    pub settings: Arc<SettingsStore>,
    pub anilist: Arc<dyn Tracker>,
    pub mal: Arc<dyn Tracker>,
    pub tokens: Arc<dyn TokenStore>,
    pub lookup: Arc<dyn MalIdLookup>,
    pub identifiers: Identifiers,
    /// The time in Unix seconds.
    pub now: Box<dyn Fn() -> i64 + Send + Sync>,
}

/// What the service tells the app.
#[derive(Debug, Clone, PartialEq)]
pub enum ServiceEvent {
    Sync(TrackerSync),
    Conflict(TrackerConflict),
    /// The watchlist or the watched marks changed: those of one show, or of many.
    LibraryChanged(Option<AnilistId>),
    /// Watched marks of a show were taken away.
    MarksCleared(AnilistId),
    /// The state of an account, or the conflicts there are, may be other ones now.
    AccountsChanged,
}

/// How a sync gets on.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TrackerSync {
    pub tracker: TrackerKind,
    pub step: SyncStep,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SyncStep {
    Started,
    /// So many of the shows were compared.
    Progress {
        done: u32,
        total: u32,
    },
    /// Either has a report or says why there is none.
    Finished {
        report: Option<SyncReport>,
        error: Option<CommandError>,
    },
    /// Something else waits to be sent now, or has failed.
    Queue,
    /// The favourites of the account were read again.
    Favourites,
    /// What the account is suggested was read again.
    Suggestions,
}

/// A show needs the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TrackerConflict {
    pub tracker: TrackerKind,
    pub anilist_id: AnilistId,
}

/// What one tracker is doing, and what it has still to be told.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackerState {
    pub tracker: TrackerKind,
    pub running: bool,
    /// Why the last sync did not reach its end.
    pub error: Option<CommandError>,
    pub outbox: Vec<OutboxRow>,
}

/// One tracker.
struct Desk {
    kind: TrackerKind,
    client: Arc<dyn Tracker>,
    /// Held by whatever is being done.
    turn: tokio::sync::Mutex<()>,
    /// Told that there is something to do, or something else.
    changed: Notify,
    /// Told that the account goes: whatever is being done ends.
    signed_out: Notify,
    seen: Mutex<Seen>,
}

#[derive(Default)]
struct Seen {
    running: bool,
    error: Option<CommandError>,
}

impl Desk {
    fn new(client: Arc<dyn Tracker>) -> Self {
        Self {
            kind: client.id(),
            client,
            turn: tokio::sync::Mutex::default(),
            changed: Notify::new(),
            signed_out: Notify::new(),
            seen: Mutex::default(),
        }
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct TrackerService {
    database: Database,
    settings: Arc<SettingsStore>,
    desks: [Desk; 2],
    tokens: Arc<dyn TokenStore>,
    lookup: Arc<dyn MalIdLookup>,
    identifiers: Identifiers,
    pending: PendingLogins,
    now: Box<dyn Fn() -> i64 + Send + Sync>,
    events: mpsc::UnboundedSender<ServiceEvent>,
}

impl TrackerService {
    /// Asks nobody before [`Self::run`].
    pub fn new(parts: ServiceParts) -> (Self, mpsc::UnboundedReceiver<ServiceEvent>) {
        let (events, told) = mpsc::unbounded_channel();
        let service = Self {
            database: parts.database,
            settings: parts.settings,
            desks: [Desk::new(parts.anilist), Desk::new(parts.mal)],
            tokens: parts.tokens,
            lookup: parts.lookup,
            identifiers: parts.identifiers,
            pending: PendingLogins::default(),
            now: parts.now,
            events,
        };
        (service, told)
    }

    /// Sends what waits and syncs from time to time, for as long as it is polled. A tracker
    /// that keeps one waiting does not hold up the other.
    pub async fn run(&self) {
        let [one, other] = &self.desks;
        tokio::join!(self.attend(one), self.attend(other));
    }

    async fn attend(&self, desk: &Desk) {
        let mut sync_at = (self.now)() + FIRST_SYNC_AFTER_S;
        loop {
            let due = match self.next_due(desk).await {
                Ok(due) => due,
                Err(error) => {
                    tracing::warn!(tracker = ?desk.kind, %error, "what waits for a tracker is not known");
                    None
                }
            };
            self.wait_until(due.map_or(sync_at, |due| due.min(sync_at)), desk)
                .await;
            if (self.now)() >= sync_at {
                match self.sync(desk, Pull::Changes).await {
                    // Without an account that is signed in there is nothing to do.
                    Ok(_) | Err(TrackerError::AuthExpired(_)) => {}
                    Err(error) => {
                        tracing::warn!(tracker = ?desk.kind, %error, "a sync did not reach its end");
                    }
                }
                let minutes = self.settings.current().trackers_pull_interval_min;
                sync_at = (self.now)() + i64::from(minutes) * 60;
            } else if let Err(error) = self.send_due(desk).await {
                tracing::warn!(tracker = ?desk.kind, %error, "what waits for a tracker was not sent");
                // What stopped it is not over at once.
                tokio::time::sleep(LOOK_AGAIN).await;
            }
        }
    }

    /// Until that time, or until something changed.
    async fn wait_until(&self, time: i64, desk: &Desk) {
        loop {
            let left = u64::try_from(time - (self.now)()).unwrap_or(0);
            if left == 0 {
                return;
            }
            tokio::select! {
                () = tokio::time::sleep(LOOK_AGAIN.min(Duration::from_secs(left))) => {}
                () = desk.changed.notified() => return,
            }
        }
    }

    /// When the next change is to be sent. None while nothing waits or nobody is signed in.
    async fn next_due(&self, desk: &Desk) -> Result<Option<i64>, TrackerError> {
        if self.connected(desk).await?.is_none() {
            return Ok(None);
        }
        let rows = self.database.outbox(desk.kind).await?;
        Ok(rows.first().and_then(|row| row.due_at))
    }

    /// The account, once the user has let the first sync run: nothing is sent before.
    async fn connected(&self, desk: &Desk) -> Result<Option<TrackerAccount>, TrackerError> {
        let account = self.database.tracker_account_get(desk.kind).await?;
        Ok(account.filter(syncs_by_itself))
    }

    /// Sends every change whose time has come.
    async fn send_due(&self, desk: &Desk) -> Result<(), TrackerError> {
        let _turn = desk.turn.lock().await;
        let sent = tokio::select! {
            sent = self.send_waiting(desk) => sent,
            () = desk.signed_out.notified() => Ok(false),
        };
        if let Ok(true) | Err(_) = sent {
            self.tell_step(desk, SyncStep::Queue);
            self.tell(ServiceEvent::AccountsChanged);
        }
        sent.map(drop)
    }

    /// Whether there was anything.
    async fn send_waiting(&self, desk: &Desk) -> Result<bool, TrackerError> {
        let Some(account) = self.connected(desk).await? else {
            return Ok(false);
        };
        let now = (self.now)();
        let due = self.database.outbox(desk.kind).await?;
        let due: Vec<OutboxRow> = due
            .into_iter()
            .filter(|row| row.due_at.is_some_and(|at| at <= now))
            .collect();
        let tell = |step| self.tell_what(desk, step);
        let syncing = self.syncing(desk, &account, &tell);
        let mut out_of_reach = None;
        for row in &due {
            let id = row.anilist_id;
            let sent = match (out_of_reach.take(), row.action) {
                // Not one more wait for each of the others.
                (Some(error), _) => Err(error),
                (None, OutboxAction::Push) => match syncing.settle_alone(id).await {
                    Ok(settled) if settled.changed_here() => {
                        self.tell(ServiceEvent::LibraryChanged(Some(id)));
                        Ok(())
                    }
                    Ok(_) => Ok(()),
                    Err(error) => Err(error),
                },
                (None, OutboxAction::Delete) => syncing.delete(id).await,
            };
            match sent {
                Ok(()) => {
                    self.database
                        .outbox_done(desk.kind, id, row.version)
                        .await?;
                }
                Err(
                    error @ (TrackerError::Storage(_)
                    | TrackerError::SecretStore(_)
                    | TrackerError::AuthExpired(_)
                    | TrackerError::ClientRevoked(_)),
                ) => {
                    syncing.note_auth_failure(&error).await;
                    return Err(error);
                }
                Err(error) => {
                    syncing.failed(id, Some(row), &error).await?;
                    if matches!(
                        error,
                        TrackerError::Network(_) | TrackerError::RateLimited { .. }
                    ) {
                        out_of_reach = Some(error);
                    }
                }
            }
        }
        Ok(!due.is_empty())
    }

    /// Syncs at once, and reads the whole list for it: what the user asks for is to be right.
    pub async fn sync_now(&self, tracker: TrackerKind) -> Result<SyncReport, TrackerError> {
        let desk = self.desk(tracker);
        self.database.outbox_retry(tracker, (self.now)()).await?;
        self.sync(desk, Pull::Whole).await
    }

    async fn sync(&self, desk: &Desk, pull: Pull) -> Result<SyncReport, TrackerError> {
        let _turn = desk.turn.lock().await;
        let account = self.database.tracker_account_get(desk.kind).await?;
        // The user may also try an account that has to sign in again.
        let account = account.filter(|account| pull == Pull::Whole || syncs_by_itself(account));
        let Some(account) = account else {
            return Err(signed_out());
        };
        desk.seen().running = true;
        self.tell_step(desk, SyncStep::Started);
        let tell = |step| self.tell_what(desk, step);
        let syncing = self.syncing(desk, &account, &tell);
        let result = tokio::select! {
            result = syncing.run(pull) => result,
            () = desk.signed_out.notified() => Err(signed_out()),
        };
        let error = result.as_ref().err().map(CommandError::from);
        {
            let mut seen = desk.seen();
            seen.running = false;
            seen.error.clone_from(&error);
        }
        let report = result.as_ref().ok().cloned();
        // Also after a failure: the shows before it were synced.
        if report
            .as_ref()
            .is_none_or(|report| report.pulled > 0 || report.merged > 0)
        {
            self.tell(ServiceEvent::LibraryChanged(None));
        }
        self.tell_step(desk, SyncStep::Finished { report, error });
        self.tell(ServiceEvent::AccountsChanged);
        result
    }

    fn syncing<'a>(
        &'a self,
        desk: &'a Desk,
        account: &'a TrackerAccount,
        tell: &'a (dyn Fn(Step) + Send + Sync),
    ) -> Syncing<'a> {
        let settings = self.settings.current();
        Syncing {
            db: &self.database,
            client: desk.client.as_ref(),
            account,
            lookup: self.lookup.as_ref(),
            sync_scores: settings.trackers_sync_scores,
            sync_notes: settings.trackers_sync_notes,
            now: self.now.as_ref(),
            tell,
        }
    }

    fn tell_what(&self, desk: &Desk, step: Step) {
        match step {
            Step::Progress { done, total } => {
                self.tell_step(desk, SyncStep::Progress { done, total });
            }
            Step::Conflict(anilist_id) => self.tell(ServiceEvent::Conflict(TrackerConflict {
                tracker: desk.kind,
                anilist_id,
            })),
            Step::Lowered(id) => self.tell(ServiceEvent::MarksCleared(id)),
        }
    }

    fn tell_step(&self, desk: &Desk, step: SyncStep) {
        let tracker = desk.kind;
        self.tell(ServiceEvent::Sync(TrackerSync { tracker, step }));
    }

    fn tell(&self, event: ServiceEvent) {
        // Nobody listens any more when the app ends.
        let _ = self.events.send(event);
    }

    fn desk(&self, tracker: TrackerKind) -> &Desk {
        let [anilist, mal] = &self.desks;
        match tracker {
            TrackerKind::Anilist => anilist,
            TrackerKind::Mal => mal,
        }
    }

    /// Something was watched. Most calls follow a saved position, which no tracker holds.
    pub async fn watched(&self, id: AnilistId) -> Result<(), TrackerError> {
        if !self.settings.current().trackers_push_on_watch {
            return Ok(());
        }
        self.changed(&[id]).await
    }

    /// The user changed the entries or the watched marks of some shows.
    pub async fn changed(&self, ids: &[AnilistId]) -> Result<(), TrackerError> {
        for desk in &self.desks {
            if self.connected(desk).await?.is_none() {
                continue;
            }
            let mut any = false;
            for id in ids {
                if has_news(&self.database, desk.kind, *id).await? {
                    self.queue(desk, *id, OutboxAction::Push).await?;
                    any = true;
                }
            }
            if any {
                self.queue_changed(desk);
            }
        }
        Ok(())
    }

    /// Any number of entries may have changed, as after an import.
    pub async fn many_changed(&self) -> Result<(), TrackerError> {
        let mut ids = Vec::new();
        for status in LibraryStatus::ALL {
            let rows = self.database.library_list(status).await?;
            ids.extend(rows.entries.into_iter().map(|row| row.anilist_id));
        }
        self.changed(&ids).await
    }

    /// A show left the list here. No sync brings it back, and with `also_on_trackers` its
    /// entries there are deleted.
    pub async fn removed(&self, id: AnilistId, also_on_trackers: bool) -> Result<(), TrackerError> {
        mark_removed_here(&self.database, id).await?;
        if !also_on_trackers {
            return Ok(());
        }
        for desk in &self.desks {
            if self.connected(desk).await?.is_some() {
                self.queue(desk, id, OutboxAction::Delete).await?;
                self.queue_changed(desk);
            }
        }
        Ok(())
    }

    async fn queue(
        &self,
        desk: &Desk,
        id: AnilistId,
        action: OutboxAction,
    ) -> Result<(), TrackerError> {
        let due_at = (self.now)() + HOLD_S;
        self.database
            .outbox_put(desk.kind, id, action, due_at)
            .await?;
        Ok(())
    }

    fn queue_changed(&self, desk: &Desk) {
        desk.changed.notify_one();
        self.tell_step(desk, SyncStep::Queue);
    }

    /// Tries everything that failed again, at once.
    pub async fn retry(&self, tracker: TrackerKind) -> Result<(), TrackerError> {
        self.database.outbox_retry(tracker, (self.now)()).await?;
        self.queue_changed(self.desk(tracker));
        Ok(())
    }

    /// What each tracker with an account is doing.
    pub async fn state(&self) -> Result<Vec<TrackerState>, TrackerError> {
        let mut states = Vec::new();
        for account in self.database.tracker_accounts_list().await? {
            let tracker = account.tracker;
            let outbox = self.database.outbox(tracker).await?;
            let seen = self.desk(tracker).seen();
            states.push(TrackerState {
                tracker,
                running: seen.running,
                error: seen.error.clone(),
                outbox,
            });
        }
        Ok(states)
    }

    /// The clients that a sign-in can go through without one of the user's own.
    pub fn identifiers(&self) -> Identifiers {
        self.identifiers
    }

    /// Starts a sign-in, in the place of one that waits. `loopback` is the address of this
    /// computer that waits for the browser, where one does.
    pub fn begin_login(
        &self,
        tracker: TrackerKind,
        loopback: Option<&str>,
    ) -> Result<LoginStart, TrackerError> {
        let settings = self.settings.current();
        let own = match tracker {
            TrackerKind::Anilist => settings.trackers_anilist_client_id.trim(),
            TrackerKind::Mal => settings.trackers_mal_client_id.trim(),
        };
        let client = if own.is_empty() {
            Client {
                id: self.identifiers.of(tracker).ok_or_else(|| {
                    TrackerError::NotConfigured("there is no client ID to sign in with".into())
                })?,
                paste_id: match tracker {
                    TrackerKind::Anilist => self.identifiers.anilist_paste,
                    TrackerKind::Mal => None,
                },
            }
        } else {
            Client {
                id: own,
                paste_id: None,
            }
        };
        let login = self.desk(tracker).client.begin_login(client, loopback)?;
        self.pending.begin(login.clone(), (self.now)());
        Ok(login)
    }

    /// Finishes the sign-in that waits, with what the user pasted.
    pub async fn finish_login(
        &self,
        tracker: TrackerKind,
        pasted: &str,
    ) -> Result<TrackerAccount, TrackerError> {
        let answer = Answer::read(pasted)?;
        let (credential, login) = self.pending.finish(tracker, answer, (self.now)())?;
        self.sign_in(login, credential).await
    }

    /// Finishes it with the address that the browser ended at.
    pub async fn finish_login_by_link(
        &self,
        tracker: TrackerKind,
        link: &str,
    ) -> Result<TrackerAccount, TrackerError> {
        let now = (self.now)();
        let (credential, login) = self.pending.finish_by_link(tracker, link, now)?;
        self.sign_in(login, credential).await
    }

    async fn sign_in(
        &self,
        login: LoginStart,
        credential: String,
    ) -> Result<TrackerAccount, TrackerError> {
        let tracker = login.tracker;
        let desk = self.desk(tracker);
        let account = desk.client.finish_login(credential, &login.details).await?;
        // A sync that runs is still about the account before.
        let _turn = desk.turn.lock().await;
        let before = self.database.tracker_account_get(tracker).await?;
        if before.is_some_and(|before| before.user_id != account.user_id) {
            // What was compared with one list says nothing of another.
            self.database.tracker_account_delete(tracker).await?;
        }
        self.database.tracker_account_upsert(&account).await?;
        let account = self.database.tracker_account_get(tracker).await?;
        desk.seen().error = None;
        desk.changed.notify_one();
        self.tell(ServiceEvent::AccountsChanged);
        account.ok_or_else(signed_out)
    }

    /// What the first sync will find. Nothing is changed on either side.
    pub async fn compare(&self, tracker: TrackerKind) -> Result<ListComparison, TrackerError> {
        let desk = self.desk(tracker);
        let _turn = desk.turn.lock().await;
        let account = self.database.tracker_account_get(tracker).await?;
        let account = account.ok_or_else(signed_out)?;
        let tell = |step| self.tell_what(desk, step);
        self.syncing(desk, &account, &tell).compare().await
    }

    /// Forgets the account and everything that was kept for it.
    pub async fn disconnect(&self, tracker: TrackerKind) -> Result<(), TrackerError> {
        let desk = self.desk(tracker);
        desk.signed_out.notify_waiters();
        let _turn = desk.turn.lock().await;
        if let Err(error) = delete_tokens_async(&self.tokens, tracker).await {
            tracing::warn!(?tracker, %error, "a token was not deleted");
        }
        self.database.tracker_account_delete(tracker).await?;
        *desk.seen() = Seen::default();
        self.tell(ServiceEvent::AccountsChanged);
        Ok(())
    }

    /// Deletes a collection, first the custom list that the AniList account has for it: the next
    /// sync would bring it back.
    pub async fn delete_collection(&self, name: &str) -> Result<(), TrackerError> {
        let collections = self.database.collections().await?;
        if collections
            .iter()
            .any(|one| one.on_anilist && one.name == name)
        {
            let desk = self.desk(TrackerKind::Anilist);
            let _turn = desk.turn.lock().await;
            let account = self.database.tracker_account_get(desk.kind).await?;
            let account = account.ok_or_else(signed_out)?;
            desk.client.delete_custom_list(&account, name).await?;
        }
        Ok(self.database.delete_collection(name).await?)
    }

    /// Settles a conflict the way the user chose. One that is gone is settled.
    pub async fn resolve(
        &self,
        conflict_id: i64,
        choice: ConflictChoice,
    ) -> Result<(), TrackerError> {
        let find = async || {
            let conflicts = self.database.sync_conflicts_list().await?;
            let found = conflicts.into_iter().find(|one| one.id == conflict_id);
            Ok::<_, TrackerError>(found)
        };
        let Some(conflict) = find().await? else {
            return Ok(());
        };
        let desk = self.desk(conflict.tracker);
        let _turn = desk.turn.lock().await;
        // A sync that ran until now may have settled it.
        let Some(conflict) = find().await? else {
            return Ok(());
        };
        let account = self.database.tracker_account_get(conflict.tracker).await?;
        let account = account.ok_or_else(signed_out)?;
        let tell = |step| self.tell_what(desk, step);
        let syncing = self.syncing(desk, &account, &tell);
        let changed = syncing.resolve(&conflict, choice).await;
        self.tell(ServiceEvent::AccountsChanged);
        if let Some(id) = changed? {
            self.tell(ServiceEvent::LibraryChanged(Some(id)));
            // The other tracker has to hear it too.
            self.changed(&[id]).await?;
        }
        Ok(())
    }
}

fn syncs_by_itself(account: &TrackerAccount) -> bool {
    account.status == TrackerAccountStatus::Connected && account.last_synced_at.is_some()
}

fn signed_out() -> TrackerError {
    TrackerError::AuthExpired("nobody is signed in".into())
}
