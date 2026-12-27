// SPDX-License-Identifier: GPL-3.0-or-later

//! Which pack comes next (docs/12-updates.md, Choosing a pack). One pure function, asked again
//! after every step, so a failure or a crash half way needs no path of its own.

use std::collections::HashSet;

use moonreel_common::pack::{PackInfo, Verdict};

use crate::manifest::EntryState;

/// The pack inside this build. The build vouches for it: a list can only take it back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bundled {
    /// Its `installed_at` says nothing: the engine puts the copy in its place.
    pub info: PackInfo,
    pub released_at: i64,
}

/// Why the packs are looked at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// The start, the interval, or a changed setting.
    Timer,
    /// The health banner has come up.
    Banner,
    /// The source has just answered something the user did.
    SourceInUse,
    /// The user pressed a button.
    Click,
    /// The user wants this pack, also with automatic updates off.
    Install(String),
}

impl Asked {
    /// Whether it lets Moonreel ask the source (docs/17-decisions.md, G40).
    pub(crate) fn is_by_the_user(&self) -> bool {
        match self {
            Self::Timer | Self::Banner => false,
            Self::SourceInUse | Self::Click | Self::Install(_) => true,
        }
    }

    /// Whether it lets Moonreel download. Otherwise an installation that fails would be tried
    /// again behind each use of the source.
    fn may_install(&self) -> bool {
        match self {
            Self::SourceInUse | Self::Banner => false,
            Self::Timer | Self::Click | Self::Install(_) => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    pub id: String,
    pub state: EntryState,
    pub released_at: i64,
    /// Whether this version of the app is in its range.
    pub fits: bool,
    pub script: String,
}

/// An installed pack that is not an untested one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Installed {
    pub id: String,
    /// Its files are the listed ones.
    pub intact: bool,
    pub test: Option<Verdict>,
    /// An unclear test is not tried again behind each use of the source.
    pub test_is_due: bool,
    pub activated_at: Option<i64>,
}

/// The pack in use, when the user fetched it past the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Untested {
    pub script: String,
    /// The release time of the newest listed pack when the user accepted this one.
    pub accepted_after: Option<i64>,
    pub is_revoked: bool,
}

impl Untested {
    /// A checked pack counts as newer with the same script too: it brings a bridge.
    fn is_older_than(&self, new: &Listed) -> bool {
        new.script == self.script
            || self
                .accepted_after
                .is_some_and(|time| new.released_at > time)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct World {
    /// None without a readable list.
    pub listed: Option<Vec<Listed>>,
    pub bundled: Listed,
    pub installed: Vec<Installed>,
    pub active: Option<String>,
    pub untested: Option<Untested>,
    /// False when the health banner is due, or when the last test of the active pack failed
    /// and it has given nothing since.
    pub works: bool,
    pub pin: Option<String>,
    /// New packs are installed without being asked for.
    pub by_itself: bool,
    pub asked: Asked,
    /// One test and one installation for each run.
    pub tested: bool,
    pub tried_install: bool,
    /// Packs the engine did not take in this run.
    pub refused: HashSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    Unpin(String),
    /// The pinned pack, or a stand-in for one that may not run any more.
    Activate(String),
    /// The newest pack takes over.
    Update(String),
    Install(String),
    Test(String),
    /// It is there for the user to install.
    Offer(String),
    /// The active pack may not run, and neither may another one that is installed.
    Stop,
    Rest,
}

impl World {
    pub fn next(&self) -> Step {
        if let Some(pin) = &self.pin {
            if self.is_gone(pin) {
                return Step::Unpin(pin.clone());
            }
            if self.is_usable(pin) {
                return if self.active.as_ref() == Some(pin) {
                    Step::Rest
                } else {
                    Step::Activate(pin.clone())
                };
            }
        }
        if let Some(untested) = &self.untested
            && !untested.is_revoked
        {
            return self.follow_untested(untested);
        }
        let Some(active) = self.active.as_ref().filter(|active| self.is_usable(active)) else {
            return self.replace_unusable();
        };
        if let Some(pin) = &self.pin {
            // Pinned and damaged or not there. Without a list it waits for one.
            return if self.listed.is_some() {
                self.install(pin)
            } else {
                Step::Rest
            };
        }
        match self.candidate() {
            Some(new) if new.id != *active => self.follow(new),
            _ => Step::Rest,
        }
    }

    /// The newest signed word that this app can follow.
    pub fn candidate(&self) -> Option<&Listed> {
        self.entries()
            .filter(|entry| entry.state == EntryState::Current && entry.fits)
            .max_by_key(|entry| (entry.released_at, &entry.id))
    }

    /// The newest pack, when it is there for the user to take: also while a pin holds it back, its
    /// test did not pass or automatic updates bring it anyway.
    pub fn waiting(&self) -> Option<&Listed> {
        let new = self.candidate()?;
        let is_active = self.active.as_ref() == Some(&new.id);
        let is_there = self.active.is_some() || self.can_install(new);
        let is_better = match &self.untested {
            Some(untested) if !untested.is_revoked => untested.is_older_than(new),
            _ => true,
        };
        (!is_active && is_there && is_better).then_some(new)
    }

    /// Signed packs that can go. The one before stays for a way back, and so does whatever
    /// would take over now.
    pub fn obsolete(&self) -> Vec<String> {
        let before = self
            .installed
            .iter()
            .filter(|pack| Some(&pack.id) != self.active.as_ref() && pack.activated_at.is_some())
            .max_by_key(|pack| pack.activated_at)
            .map(|pack| &pack.id);
        let kept = [
            Some(&self.bundled.id),
            self.active.as_ref(),
            self.pin.as_ref(),
            before,
            self.candidate().map(|entry| &entry.id),
            self.stand_in(),
        ];
        self.installed
            .iter()
            .filter(|pack| !kept.contains(&Some(&pack.id)))
            .map(|pack| pack.id.clone())
            .collect()
    }

    /// The active pack, when the list has taken it back.
    pub fn withdrawn(&self) -> Option<&String> {
        let by_script = self.untested.as_ref().is_some_and(|pack| pack.is_revoked);
        let by_id = |id: &&String| {
            self.entry(id)
                .is_some_and(|entry| entry.state == EntryState::Revoked)
        };
        self.active.as_ref().filter(|id| by_script || by_id(id))
    }

    fn follow(&self, new: &Listed) -> Step {
        let id = new.id.clone();
        if !self.wants(&id) {
            return Step::Offer(id);
        }
        let Some(copy) = self.copy(&id) else {
            return self.install(&id);
        };
        if self.refused.contains(&id) {
            return Step::Rest;
        }
        let may_test = self.asked.is_by_the_user() && !self.tested;
        let behind_the_user = self.asked == Asked::SourceInUse;
        match copy.test {
            Some(Verdict::Passed) => Step::Update(id),
            Some(Verdict::Failed) if may_test && !behind_the_user => Step::Test(id),
            Some(Verdict::Failed) if !self.works => Step::Update(id),
            Some(Verdict::Failed) => Step::Rest,
            _ if may_test && (!behind_the_user || copy.test_is_due) => Step::Test(id),
            // Nothing is lost, and nobody is asked.
            _ if !self.works => Step::Update(id),
            _ => Step::Rest,
        }
    }

    /// A signed pack that came out after the user took an unchecked script replaces it, and so
    /// does one with the same script, also with automatic updates off.
    fn follow_untested(&self, untested: &Untested) -> Step {
        match self.candidate().filter(|new| untested.is_older_than(new)) {
            None => Step::Rest,
            Some(new) if self.is_usable(&new.id) => Step::Update(new.id.clone()),
            Some(new) => self.install(&new.id),
        }
    }

    fn replace_unusable(&self) -> Step {
        if let Some(id) = self.stand_in() {
            return Step::Activate(id.clone());
        }
        // Before anything else: a download can take long, and the user can ignore an offer.
        if self.active.is_some() {
            return Step::Stop;
        }
        match self.candidate().filter(|new| self.can_install(new)) {
            Some(new) if !self.wants(&new.id) => Step::Offer(new.id.clone()),
            Some(new) => self.install(&new.id),
            None => Step::Rest,
        }
    }

    /// What takes over at once when the active pack may not run.
    fn stand_in(&self) -> Option<&String> {
        self.entries()
            .filter(|entry| self.is_usable(&entry.id))
            .max_by_key(|entry| {
                let test = self.copy(&entry.id).and_then(|copy| copy.test);
                (
                    test != Some(Verdict::Failed),
                    entry.state == EntryState::Current,
                    entry.released_at,
                    &entry.id,
                )
            })
            .map(|entry| &entry.id)
    }

    /// The pack that comes with the app is put back by a repair and by nothing else. Without a pack
    /// in use the engine has refused it.
    fn can_install(&self, new: &Listed) -> bool {
        new.id != self.bundled.id
    }

    fn install(&self, id: &str) -> Step {
        if self.asked.may_install() && !self.tried_install && id != self.bundled.id {
            Step::Install(id.into())
        } else {
            Step::Rest
        }
    }

    fn wants(&self, id: &str) -> bool {
        self.by_itself
            || self.pin.as_deref() == Some(id)
            || matches!(&self.asked, Asked::Install(wanted) if wanted == id)
    }

    /// A pin on a signed pack only waits while there is no list at all.
    fn is_gone(&self, pin: &str) -> bool {
        let is_known = self.listed.is_some() || pin == self.bundled.id;
        is_known && !self.may_run(pin)
    }

    fn entries(&self) -> impl Iterator<Item = &Listed> {
        let listed = self.listed.iter().flatten();
        let is_listed = self.entry_of_the_list(&self.bundled.id).is_some();
        listed.chain((!is_listed).then_some(&self.bundled))
    }

    fn entry(&self, id: &str) -> Option<&Listed> {
        self.entries().find(|entry| entry.id == id)
    }

    fn entry_of_the_list(&self, id: &str) -> Option<&Listed> {
        self.listed.iter().flatten().find(|entry| entry.id == id)
    }

    fn may_run(&self, id: &str) -> bool {
        self.entry(id)
            .is_some_and(|entry| entry.state != EntryState::Revoked && entry.fits)
    }

    fn copy(&self, id: &str) -> Option<&Installed> {
        self.installed
            .iter()
            .find(|pack| pack.id == id && pack.intact)
    }

    fn is_usable(&self, id: &str) -> bool {
        self.may_run(id) && self.copy(id).is_some() && !self.refused.contains(id)
    }
}
