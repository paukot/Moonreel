// SPDX-License-Identifier: GPL-3.0-or-later

//! The escape hatch: the newest ani-cli, which nobody has checked for Moonreel
//! (docs/12-updates.md, The escape hatch).

use moonreel_common::pack::{PackInfo, PackOrigin};
use sha2::{Digest, Sha256};

use super::{
    Asked, CancellationToken, Duration, EntryState, PackRow, Run, StoredPack, Tested, Updates,
    UpdatesError, UserAct, Verdict, fetch_bounded, lock, or_default, row, unix_now,
};
use crate::manifest::UNTESTED;
use crate::script::{is_below, version_of};
use crate::status::Fetched;

const LARGEST: u64 = 300_000;
const LONGEST: Duration = Duration::from_secs(20);

/// The script that was fetched last and that the user has not answered for. In memory: nothing
/// can change it before the answer, and nothing is left of it after a crash.
#[derive(Debug, Default)]
pub(super) struct Hatch {
    held: Option<Held>,
    fetching: CancellationToken,
}

#[derive(Debug, Clone)]
struct Held {
    script: Vec<u8>,
    sha256: String,
    version: String,
}

impl Updates {
    /// Fetches the newest script and looks at it. Nothing is written and nothing is run.
    pub async fn fetch_untested(&self) -> Result<Fetched, UpdatesError> {
        let fetching = CancellationToken::new();
        {
            // A newer request takes the place of the one before, and of what it has found.
            let mut hatch = lock(&self.hatch);
            hatch.fetching.cancel();
            *hatch = Hatch {
                held: None,
                fetching: fetching.clone(),
            };
        }
        let script = self.fetch_script(&fetching).await?;
        let version = version_of(&script)
            .map_err(|reason| UpdatesError::UntestedRejected(reason.into()))?
            .to_owned();
        let sha256 = hex::encode(Sha256::digest(&script));
        if self.is_withdrawn(&sha256) {
            return Err(UpdatesError::UntestedWithdrawn);
        }
        if let Some(known) = self.known(&sha256).await? {
            return Ok(known);
        }

        let size = script.len();
        let mut hatch = lock(&self.hatch);
        // Checked under the same lock that a discard takes.
        if fetching.is_cancelled() {
            return Err(UpdatesError::UntestedFetchFailed("cancelled".into()));
        }
        hatch.held = Some(Held {
            script,
            sha256: sha256.clone(),
            version: version.clone(),
        });
        Ok(Fetched::Unchecked {
            version,
            sha256,
            size,
        })
    }

    /// Lets go of the script, and of a request for one.
    pub fn discard_untested(&self) {
        let mut hatch = lock(&self.hatch);
        hatch.fetching.cancel();
        hatch.held = None;
    }

    /// The user takes the script with this checksum, which they have been shown: it is installed,
    /// tested, and used if it passes. Otherwise the pack in use stays. Also tests again one that
    /// was taken before and is not in use.
    pub async fn accept_untested(&self, sha256: &str) -> Result<Tested, UpdatesError> {
        let _changing = self.changing.lock().await;
        let engine = self.engine.get().ok_or(UpdatesError::UntestedExpired)?;
        // A newer list can have come since it was shown.
        if self.is_withdrawn(sha256) {
            self.discard_untested();
            return Err(UpdatesError::UntestedWithdrawn);
        }
        let held = lock(&self.hatch).held.take_if(|held| held.sha256 == sha256);
        let id = match held {
            Some(held) => self.install_untested(held).await?,
            None => self.accepted_before(sha256).await?,
        };

        let begun = Verdict::Unclear.name();
        let _testing = self.begin_test(&id);
        self.database.set_pack_test(&id, begun, unix_now()).await?;
        let tested = engine.test(&id, UserAct(())).await;
        let (verdict, stopped) = (tested.verdict, &tested.stopped);
        tracing::info!(pack = %id, ?verdict, ?stopped, "an untested pack was tested");
        self.database
            .set_pack_test(&id, verdict.name(), unix_now())
            .await?;
        if verdict == Verdict::Passed {
            engine.use_pack(Some(&id), true).await;
            if engine.active().as_ref() != Some(&id) {
                return Err(UpdatesError::PackInstallFailed {
                    pack: id,
                    detail: "the engine could not use it".into(),
                });
            }
            // The later word of the user. Before it, a failure would have cost them the pin.
            self.set_pin(None).await?;
        }
        self.forget_untested(Some(&id)).await;
        self.packs_changed.send_replace(());
        Ok(tested)
    }

    async fn fetch_script(&self, cancel: &CancellationToken) -> Result<Vec<u8>, UpdatesError> {
        let failed = |why: &str| UpdatesError::UntestedFetchFailed(why.into());
        let base = self.upstream.as_deref();
        let base = base.ok_or_else(|| failed("this build knows no place for it"))?;
        let http = self.connection.client();
        let http = http.ok_or_else(|| failed("no usable connection"))?;
        let listed = self
            .signed_list()
            .and_then(|list| list.manifest.untested_url.clone())
            .filter(|url| is_below(base, url));
        let url = listed.unwrap_or_else(|| format!("{base}master/ani-cli"));

        let fetched = fetch_bounded(&http, &url, LARGEST, LONGEST, cancel)
            .await
            .map_err(|error| failed(&error.to_string()))?;
        // The client looks only at the hosts of a redirect.
        if !is_below(base, &fetched.final_url) {
            return Err(failed("it was redirected to another place"));
        }
        Ok(fetched.bytes)
    }

    fn is_withdrawn(&self, sha256: &str) -> bool {
        self.signed_list()
            .is_some_and(|list| list.manifest.is_revoked_script(sha256))
    }

    /// A pack with this very script, so that there is nothing to take unchecked.
    async fn known(&self, sha256: &str) -> Result<Option<Fetched>, UpdatesError> {
        let rows = self.database.packs().await?;
        let active = self.active();
        let is_active = |row: &StoredPack| active.as_ref() == Some(&row.pack.id);
        let is_checked = |origin: &str| origin != PackOrigin::Untested.name();
        // Packs that differ only in their bridge have the same script.
        let same = rows
            .iter()
            .filter(|row| row.pack.ani_cli_sha256 == sha256)
            .max_by_key(|row| (is_active(row), is_checked(&row.pack.origin)));
        if let Some(row) = same {
            return Ok(Some(Fetched::Installed {
                pack: row.pack.id.clone(),
                version: row.pack.ani_cli_version.clone(),
                sha256: sha256.into(),
                is_checked: is_checked(&row.pack.origin),
                active: is_active(row),
            }));
        }
        let world = self.world(&Asked::Click, Run::default()).await;
        Ok(world
            .candidate()
            .filter(|entry| entry.script == sha256 && entry.state == EntryState::Current)
            .map(|entry| Fetched::Listed {
                pack: entry.id.clone(),
                version: self.ani_cli_version(&entry.id),
            }))
    }

    async fn install_untested(&self, held: Held) -> Result<String, UpdatesError> {
        let id = format!("{UNTESTED}{}", &held.sha256[..12]);
        let info = PackInfo {
            id: id.clone(),
            ani_cli_version: held.version,
            ani_cli_commit: None,
            ani_cli_sha256: held.sha256,
            // It does not say which one it uses, and an address of another one would lead to
            // the wrong show.
            provider: id.clone(),
            bridge_protocol: None,
            bridge_sha256: None,
            mode_scope: moonreel_common::pack::ModeScope::All,
            min_app_version: None,
            origin: PackOrigin::Untested,
            installed_at: jiff::Timestamp::now().to_string(),
        };
        self.packs.write(&info, held.script).await?;
        // The row is the acceptance, so it comes last.
        self.write_acceptance(&row(&info)).await?;
        tracing::info!(pack = %id, "the user took an untested script");
        Ok(id)
    }

    /// The user takes it now, past every pack that is listed now.
    async fn write_acceptance(&self, pack: &PackRow) -> Result<(), UpdatesError> {
        let world = self.world(&Asked::Click, Run::default()).await;
        // Whatever can be used later is newer than nothing.
        let newest = world.candidate().map_or(0, |entry| entry.released_at);
        Ok(self.database.accept_pack(pack, newest).await?)
    }

    async fn accepted_before(&self, sha256: &str) -> Result<String, UpdatesError> {
        let rows = self.database.packs().await?;
        let row = rows
            .into_iter()
            .find(|row| {
                row.pack.origin == PackOrigin::Untested.name() && row.pack.ani_cli_sha256 == sha256
            })
            .ok_or(UpdatesError::UntestedExpired)?;
        if self.packs.has(&row.pack.id, sha256).await {
            // Chosen again, so what was released since the first time does not undo it.
            self.write_acceptance(&row.pack).await?;
            return Ok(row.pack.id);
        }
        self.delete(&row.pack.id).await?;
        Err(UpdatesError::UntestedExpired)
    }

    /// Deletes the untested packs that are neither `kept` nor in use.
    async fn forget_untested(&self, kept: Option<&str>) {
        let active = self.active();
        for row in or_default(self.database.packs().await) {
            let id = &row.pack.id;
            let is_needed = kept == Some(id) || active.as_ref() == Some(id);
            if row.pack.origin == PackOrigin::Untested.name() && !is_needed {
                super::quietly(self.delete(id).await);
            }
        }
    }

    /// The same for one that was in use and has been left, or that was withdrawn. One that failed
    /// its test stays, so that the page can say so.
    pub(super) async fn clear_untested(&self) {
        let active = self.active();
        if active.is_none() {
            // The one that was stopped is still to be named when another takes its place.
            return;
        }
        for row in or_default(self.database.packs().await) {
            let is_over = row.activated_at.is_some() || self.is_withdrawn(&row.pack.ani_cli_sha256);
            if row.pack.origin == PackOrigin::Untested.name()
                && active.as_ref() != Some(&row.pack.id)
                && is_over
            {
                super::quietly(self.delete(&row.pack.id).await);
            }
        }
    }
}
