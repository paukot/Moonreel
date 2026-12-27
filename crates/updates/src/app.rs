// SPDX-License-Identifier: GPL-3.0-or-later

//! Looks for a newer Moonreel and keeps what is known of it (docs/12-updates.md, The app). The
//! list of versions is not signed, so nothing it says is believed further than it is checked
//! here. Getting the new version and checking its signature is the host's.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::civil::Date;
use moonreel_common::error::CommandError;
use moonreel_common::http::{Connection, HttpClient};
use moonreel_storage::StorageError;
use moonreel_storage::settings::{SettingsStore, UpdateChannel};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{Notify, watch};
use tokio::time::{Instant, sleep};
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

use crate::error::UpdatesError;
use crate::fetch::{FetchError, fetch_bounded};

const LARGEST_LIST: u64 = 256 * 1024;
const LONGEST_FETCH: Duration = Duration::from_secs(30);
/// The start has other things to do.
const FIRST_CHECK: Duration = Duration::from_secs(30);
/// How often the wall clock is read: a timer does not count the time the computer slept.
const LOOK_AGAIN: Duration = Duration::from_secs(60);
const BETWEEN_CHECKS: i64 = 24 * 60 * 60;
const AFTER_A_FAILURE: i64 = 60 * 60;
/// At most five a second reach the page.
const BETWEEN_NEWS: Duration = Duration::from_millis(200);

const LONGEST_VERSION: usize = 40;
const LONGEST_TEXT: usize = 500;
const MOST_TEXTS: usize = 60;

/// Where the list of each channel is.
pub struct AppPlaces {
    pub stable: String,
    pub beta: String,
}

impl Default for AppPlaces {
    fn default() -> Self {
        Self {
            stable: "https://github.com/paukot/Moonreel/releases/latest/download/latest.json"
                .into(),
            beta: "https://raw.githubusercontent.com/paukot/Moonreel/release-channels/beta.json"
                .into(),
        }
    }
}

pub struct AppUpdatesParts {
    pub settings: Arc<SettingsStore>,
    /// Of this app.
    pub version: String,
    /// None in a build that has no key for what it would get: it asks nobody.
    pub places: Option<AppPlaces>,
    /// Whether this copy can put a new version in its own place.
    pub can_install: bool,
    /// The project's address, without a slash at its end.
    pub repository: String,
    pub http: Option<HttpClient>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AppUpdate {
    pub state: AppUpdateState,
    /// A version that is newer than this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub offer: Option<AppOffer>,
    /// The last check of this channel that got an answer, in Unix seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub checked_at: Option<i64>,
    /// Whether that was in this run. Only then is no offer the same as no newer version.
    pub answered: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AppUpdateState {
    /// This build does not look for new versions.
    Off,
    Idle,
    Checking,
    Downloading {
        #[ts(type = "number")]
        received: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional, type = "number")]
        total: Option<u64>,
    },
    /// It takes the old one's place. No way back from here.
    Installing,
    /// It has, and the old one goes on until the app ends. The next start is that of the new one.
    Installed,
    Restarting,
    /// The new version was not installed.
    Failed {
        error: CommandError,
    },
}

impl AppUpdateState {
    /// The offer was taken on, and no other one takes its place. Also not once it is installed:
    /// the file is no longer the one that runs, and may not be replaced until it does.
    fn is_taken_on(&self) -> bool {
        matches!(
            self,
            Self::Downloading { .. } | Self::Installing | Self::Installed | Self::Restarting
        )
    }

    /// Nothing is being installed, and nothing was that failed.
    fn is_at_rest(&self) -> bool {
        matches!(self, Self::Off | Self::Idle | Self::Checking)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct AppOffer {
    pub version: String,
    /// The page of this version, made here and not taken from the list.
    pub page: String,
    /// Whether this copy can install it. Otherwise it only says so.
    pub can_install: bool,
    /// The user does not want to hear of it.
    pub skipped: bool,
    /// Its entry in the changelog.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub changes: Option<AppChanges>,
}

/// As `scripts/changelog.mjs` reads an entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AppChanges {
    pub version: String,
    /// As `2027-03-01`.
    pub date: String,
    pub intro: Vec<String>,
    pub sections: Vec<AppChangesSection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AppChangesSection {
    pub kind: AppChangeKind,
    pub points: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum AppChangeKind {
    New,
    Improved,
    Fixed,
}

impl AppChanges {
    /// None unless the page can show it as it is: a date that is none stops the page, and a
    /// text without end pushes everything else away.
    fn checked(value: &Value, version: &str) -> Option<Self> {
        let changes = Self::deserialize(value).ok()?;
        let date: Date = changes.date.parse().ok()?;
        let texts = || {
            let points = changes.sections.iter().flat_map(|section| &section.points);
            changes.intro.iter().chain(points)
        };
        let is_whole = changes.version == version
            && date.to_string() == changes.date
            && (1..=MOST_TEXTS).contains(&texts().count())
            && changes.sections.len() <= MOST_TEXTS
            && changes.sections.iter().all(|part| !part.points.is_empty())
            && texts().all(|text| is_a_text(text));
        is_whole.then_some(changes)
    }
}

fn is_a_text(text: &str) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= LONGEST_TEXT
        && !text.chars().any(char::is_control)
}

/// When the list of the channel is asked for without a click.
#[derive(Default)]
struct Schedule {
    /// The channel was chosen in this run, and its list has not answered yet.
    is_owed: bool,
    /// When it last was, and how long to wait from there.
    last: Option<(i64, i64)>,
}

impl Schedule {
    fn of_a_chosen_channel() -> Self {
        Self {
            is_owed: true,
            last: None,
        }
    }

    fn is_due(&self, auto_check: bool, now: i64) -> bool {
        let is_time = self.last.is_none_or(|(at, wait)| {
            // A clock that was set back would keep it waiting.
            now < at || now - at >= wait
        });
        is_time && (auto_check || self.is_owed)
    }

    fn has_answered(&mut self, now: i64) {
        self.is_owed = false;
        self.last = Some((now, BETWEEN_CHECKS));
    }

    fn has_failed(&mut self, now: i64) {
        self.last = Some((now, AFTER_A_FAILURE));
    }
}

/// What the last list said.
struct Known {
    /// The one the time of the last check and the schedule are of.
    channel: UpdateChannel,
    schedule: Schedule,
    /// The one the offer is of. It is another one while an offer is kept that was taken on.
    offered_in: UpdateChannel,
    /// As it came, for the one that installs it.
    list: Option<Value>,
}

pub struct AppUpdates {
    settings: Arc<SettingsStore>,
    version: Option<Version>,
    places: Option<AppPlaces>,
    can_install: bool,
    repository: String,
    http: Connection,
    status: watch::Sender<AppUpdate>,
    /// Locked before the status, which is told from under it.
    known: Mutex<Known>,
    /// Of the download that runs.
    cancel: Mutex<CancellationToken>,
    checking: tokio::sync::Mutex<()>,
    settings_changed: Notify,
}

impl AppUpdates {
    pub fn new(parts: AppUpdatesParts) -> Self {
        let state = match parts.places {
            Some(_) => AppUpdateState::Idle,
            None => AppUpdateState::Off,
        };
        let checked_at = parts.settings.internal().last_app_check;
        let channel = parts.settings.current().updates_channel;
        Self {
            version: Version::parse(&parts.version).ok(),
            places: parts.places,
            can_install: parts.can_install,
            repository: parts.repository,
            http: Connection::new(parts.http),
            status: watch::Sender::new(AppUpdate {
                state,
                offer: None,
                checked_at,
                answered: false,
            }),
            known: Mutex::new(Known {
                channel,
                schedule: Schedule::default(),
                offered_in: channel,
                list: None,
            }),
            settings: parts.settings,
            cancel: Mutex::default(),
            checking: tokio::sync::Mutex::default(),
            settings_changed: Notify::new(),
        }
    }

    pub fn status(&self) -> AppUpdate {
        self.status.borrow().clone()
    }

    pub fn changes(&self) -> watch::Receiver<AppUpdate> {
        self.status.subscribe()
    }

    pub fn set_client(&self, http: Option<HttpClient>) {
        self.http.set(http);
    }

    /// Takes a new channel and a version that is not skipped any more.
    pub fn settings_changed(&self) {
        let channel = self.settings.current().updates_channel;
        {
            let mut known = self.known();
            if known.channel != channel {
                known.channel = channel;
                known.schedule = Schedule::of_a_chosen_channel();
                self.status.send_modify(|status| {
                    status.checked_at = None;
                    status.answered = false;
                });
            }
            // What is being installed stays, and so does the reason why it was not: this is
            // called again after an installation.
            let goes = known.offered_in != channel
                && self.status.send_if_modified(|status| {
                    let goes = status.state.is_at_rest();
                    if goes {
                        status.offer = None;
                    }
                    goes
                });
            if goes {
                known.offered_in = channel;
                known.list = None;
            }
        }
        self.look_at_skipped();
        self.settings_changed.notify_one();
    }

    fn look_at_skipped(&self) {
        let skipped = self.settings.current().updates_skipped_version.clone();
        self.status.send_if_modified(|status| {
            let Some(offer) = &mut status.offer else {
                return false;
            };
            let is_skipped = skipped.as_ref() == Some(&offer.version);
            std::mem::replace(&mut offer.skipped, is_skipped) != is_skipped
        });
    }

    /// Looks for a newer version each day, and at once in another channel. `now` is the wall
    /// clock in Unix seconds. Ends only when it is dropped, or at once in a build that asks
    /// nobody.
    pub async fn run(&self, now: impl Fn() -> i64) {
        if self.places.is_none() {
            tracing::info!("this build has no key for a new version and looks for none");
            return;
        }
        sleep(FIRST_CHECK).await;
        loop {
            let auto_check = self.settings.current().updates_app_auto_check;
            let is_due = self.known().schedule.is_due(auto_check, now());
            if is_due && let Err(error) = self.look(now(), By::Itself).await {
                tracing::warn!(%error, "no newer version of the app could be looked for");
            }
            tokio::select! {
                () = sleep(LOOK_AGAIN) => {}
                () = self.settings_changed.notified() => {}
            }
        }
    }

    /// Asks the list of the channel, for the user. While a version is being installed it asks
    /// nobody.
    pub async fn check(&self, now: i64) -> Result<AppUpdate, UpdatesError> {
        self.look(now, By::TheUser).await?;
        Ok(self.status())
    }

    async fn look(&self, now: i64, by: By) -> Result<(), UpdatesError> {
        let Some(places) = &self.places else {
            return Ok(());
        };
        let _one_at_a_time = self.checking.lock().await;
        // It was that of another channel.
        let is_stale = self.status.borrow().checked_at.is_none();
        if is_stale && self.settings.internal().last_app_check.is_some() {
            self.keep_time(None).await;
        }
        if self.status.borrow().state.is_taken_on() {
            return Ok(());
        }
        // Why an installation failed stays until there is an answer.
        self.status.send_if_modified(|status| {
            let begins = status.state == AppUpdateState::Idle;
            if begins {
                status.state = AppUpdateState::Checking;
            }
            begins
        });
        // Also when this is dropped halfway.
        let idle = Idle(&self.status);
        let channel = self.settings.current().updates_channel;
        let place = match channel {
            UpdateChannel::Stable => &places.stable,
            UpdateChannel::Beta => &places.beta,
        };
        let answer = self.ask(place, channel).await;
        {
            let mut known = self.known();
            // Another channel was chosen meanwhile: it is still to be asked.
            if known.channel != channel || self.settings.current().updates_channel != channel {
                return Ok(());
            }
            let (offer, list) = match answer {
                Ok(answer) => answer,
                Err(error) => {
                    // A click that got no answer does not put off the next look.
                    if by == By::Itself {
                        known.schedule.has_failed(now);
                    }
                    return Err(error);
                }
            };
            let mut is_offered = false;
            let taken = self.status.send_if_modified(|status| {
                // A version is on its way since.
                if status.state.is_taken_on() {
                    return false;
                }
                status.checked_at = Some(now);
                status.answered = true;
                if matches!(status.state, AppUpdateState::Failed { .. }) {
                    let failed = status.offer.as_ref().map(|offer| &offer.version);
                    let is_news = offer
                        .as_ref()
                        .is_some_and(|new| Some(&new.version) != failed);
                    // Without a click the user may not have seen yet why it failed.
                    if by == By::TheUser || is_news {
                        status.state = AppUpdateState::Idle;
                    } else if offer.is_none() {
                        return true;
                    }
                }
                status.offer = offer;
                is_offered = true;
                true
            });
            if !taken {
                return Ok(());
            }
            known.schedule.has_answered(now);
            if is_offered {
                known.offered_in = channel;
                known.list = list;
            }
        }
        self.look_at_skipped();
        self.keep_time(Some(now)).await;
        drop(idle);
        Ok(())
    }

    /// The time of the last check, for the next start.
    async fn keep_time(&self, time: Option<i64>) {
        let time = json!(time);
        let kept = self.settings.set("updates.last_app_check", &time);
        // A database that cannot be written, such as that of a newer Moonreel, is where a new
        // version helps most.
        if let Err(error) = kept.await {
            tracing::warn!(%error, "the time of the check is not kept");
        }
    }

    async fn ask(
        &self,
        place: &str,
        channel: UpdateChannel,
    ) -> Result<(Option<AppOffer>, Option<Value>), UpdatesError> {
        let failed = |why: String| UpdatesError::AppCheckFailed(why);
        let http = self.http.client();
        let http = http.ok_or_else(|| failed("the proxy setting cannot be used".into()))?;
        let never = CancellationToken::new();
        let got = match fetch_bounded(&http, place, LARGEST_LIST, LONGEST_FETCH, &never).await {
            Ok(got) => got,
            // GitHub's answer while there are only test versions.
            Err(FetchError::NotFound) if channel == UpdateChannel::Stable => {
                return Ok((None, None));
            }
            Err(error) => return Err(failed(error.to_string())),
        };
        let list: Value = serde_json::from_slice(&got.bytes)
            .map_err(|error| failed(format!("not a list of versions: {error}")))?;
        let offer = self.decide(&list).map_err(|why| failed(why.into()))?;
        Ok((offer, Some(list)))
    }

    /// What the list offers this copy: a newer version, or nothing.
    fn decide(&self, list: &Value) -> Result<Option<AppOffer>, &'static str> {
        let current = self
            .version
            .as_ref()
            .ok_or("this app's version is not one")?;
        let text = list.get("version").and_then(Value::as_str);
        let offered = text
            .filter(|text| text.len() <= LONGEST_VERSION)
            .and_then(|text| Version::parse(text).ok())
            .ok_or("the list names no version")?;
        // The part behind a `+` does not make a version newer.
        if offered.cmp_precedence(current).is_le() {
            return Ok(None);
        }
        let version = offered.to_string();
        let changes = list.get("changes").and_then(|changes| {
            let checked = AppChanges::checked(changes, &version);
            if checked.is_none() {
                tracing::warn!("what is new in the offered version cannot be shown");
            }
            checked
        });
        Ok(Some(AppOffer {
            page: format!("{}/releases/tag/v{version}", self.repository),
            can_install: self.can_install,
            skipped: false,
            changes,
            version,
        }))
    }

    /// Hides the offer of this version until there is a newer one.
    pub async fn skip(&self, version: &str) -> Result<(), StorageError> {
        let is_offered = |offer: &AppOffer| offer.version == version;
        if !self.status.borrow().offer.as_ref().is_some_and(is_offered) {
            return Ok(());
        }
        self.settings
            .set("updates.skipped_version", &json!(version))
            .await?;
        self.look_at_skipped();
        Ok(())
    }

    /// Takes the offer on. None when there is none that this copy can install, or when it is on
    /// its way already.
    pub fn begin_install(self: &Arc<Self>) -> Option<AppInstall> {
        let known = self.known();
        let list = known.list.clone()?;
        let cancel = CancellationToken::new();
        let mut taken = None;
        self.status.send_if_modified(|status| {
            let offer = status.offer.as_ref().filter(|offer| offer.can_install);
            if let Some(offer) = offer
                && !status.state.is_taken_on()
            {
                taken = Some(offer.version.clone());
                *lock(&self.cancel) = cancel.clone();
                status.state = AppUpdateState::Downloading {
                    received: 0,
                    total: None,
                };
            }
            taken.is_some()
        });
        let version = taken?;
        Some(AppInstall {
            updates: self.clone(),
            version,
            list,
            cancel,
            told_at: Instant::now(),
            is_over: false,
        })
    }

    /// The restart into the installed version. False when there is none, or it has begun.
    pub fn begin_restart(&self) -> bool {
        self.status.send_if_modified(|status| {
            let begins = status.state == AppUpdateState::Installed;
            if begins {
                status.state = AppUpdateState::Restarting;
            }
            begins
        })
    }

    /// Ends the download. Nothing happens any more once the new version takes its place.
    pub fn cancel_install(&self) {
        // Under the lock of the state, so that it cannot go on in between.
        self.status.send_if_modified(|status| {
            if matches!(status.state, AppUpdateState::Downloading { .. }) {
                lock(&self.cancel).cancel();
            }
            false
        });
    }

    /// Before the app ends: nothing is fetched any more, and a file that is being written is
    /// written to its end.
    pub async fn close(&self) {
        self.cancel_install();
        let mut status = self.status.subscribe();
        // Fails only without a sender, and that is here.
        let _ = status
            .wait_for(|status| status.state != AppUpdateState::Installing)
            .await;
    }

    /// The client of the check, whose rules a download has to follow too.
    pub fn client(&self) -> Option<HttpClient> {
        self.http.client()
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        lock(&self.known)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic while it was held leaves nothing half done.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Who asks for a check.
#[derive(Clone, Copy, PartialEq, Eq)]
enum By {
    Itself,
    TheUser,
}

/// Ends a check, however it ends.
struct Idle<'a>(&'a watch::Sender<AppUpdate>);

impl Drop for Idle<'_> {
    fn drop(&mut self) {
        self.0.send_if_modified(|status| {
            let is_checking = status.state == AppUpdateState::Checking;
            if is_checking {
                status.state = AppUpdateState::Idle;
            }
            is_checking
        });
    }
}

/// One installation, which tells how far it is. Dropped before its end it counts as given up.
pub struct AppInstall {
    updates: Arc<AppUpdates>,
    pub version: String,
    /// The list as it came.
    pub list: Value,
    pub cancel: CancellationToken,
    told_at: Instant,
    is_over: bool,
}

impl AppInstall {
    /// So many bytes are there. Not each call reaches the page.
    pub fn received(&mut self, received: u64, total: Option<u64>) {
        if self.told_at.elapsed() >= BETWEEN_NEWS {
            self.told_at = Instant::now();
            self.tell(AppUpdateState::Downloading { received, total });
        }
    }

    /// The download is there and is about to take its place. False when it was cancelled just
    /// before.
    pub fn is_received(&self) -> bool {
        self.updates.status.send_if_modified(|status| {
            let goes_on = !self.cancel.is_cancelled();
            if goes_on {
                status.state = AppUpdateState::Installing;
            }
            goes_on
        })
    }

    /// The new version is in its place, and the app starts again now or when the user wants it.
    pub fn is_installed(mut self, restarts: bool) {
        self.is_over = true;
        self.tell(if restarts {
            AppUpdateState::Restarting
        } else {
            AppUpdateState::Installed
        });
    }

    pub fn has_failed(mut self, error: CommandError) {
        self.is_over = true;
        self.tell(AppUpdateState::Failed { error });
    }

    fn tell(&self, state: AppUpdateState) {
        self.updates
            .status
            .send_modify(|status| status.state = state);
    }
}

impl Drop for AppInstall {
    fn drop(&mut self) {
        if !self.is_over {
            self.tell(AppUpdateState::Idle);
        }
        // A channel chosen meanwhile.
        self.updates.settings_changed();
    }
}

#[cfg(test)]
#[path = "app_test.rs"]
mod app_test;
