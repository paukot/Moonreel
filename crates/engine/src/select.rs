// SPDX-License-Identifier: GPL-3.0-or-later

//! Which pack runs, and in which mode (docs/04-engine-ani-cli.md, Which pack and mode is
//! used).

use std::path::{Component, Path};

use moonreel_common::time::unix_now;
use moonreel_storage::{Database, PackRow};
use tokio_util::sync::CancellationToken;

use crate::bridge::{Bridge, BridgeFailure};
use crate::bundled::{self, PackFolders};
use crate::error::EngineError;
use crate::fallback_parser;
use crate::launcher::Launcher;
use crate::pack::{Bundled, ModeScope, Pack, PackList, Trust, blocking};
use crate::service::or_default;
use crate::types::EngineMode;

/// The pack in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Active {
    pub pack: Pack,
    pub trust: Trust,
    pub mode: EngineMode,
    /// The mode is not the pack's own: see [`EngineParts::force_fallback`].
    ///
    /// [`EngineParts::force_fallback`]: crate::service::EngineParts::force_fallback
    pub forced: bool,
    pub mode_scope: ModeScope,
    pub user_agent: Option<String>,
}

/// Where a pack may come from.
#[derive(Clone, Copy)]
pub(crate) struct Sources<'a> {
    pub database: &'a Database,
    pub folders: &'a PackFolders,
    pub bundled: &'a Bundled,
    pub listed: &'a PackList,
}

/// The pack marked active, if it may still run; otherwise the bundled one.
pub(crate) async fn choose_pack(sources: Sources<'_>) -> Result<(Pack, Trust), EngineError> {
    let Sources {
        database,
        folders,
        bundled,
        ..
    } = sources;
    if let Err(error) = bundled::remove_others(folders, bundled).await {
        tracing::warn!(%error, "an old bundled pack could not be removed");
    }
    or_default(database.delete_bundled_packs_except(&bundled.id).await);

    if let Some(row) = or_default(database.active_pack().await)
        && row.id != bundled.id
    {
        match open(sources, &row.id).await {
            Ok(found) => return Ok(found),
            Err(error) => tracing::warn!(%error, "the active pack cannot be used"),
        }
    }
    open(sources, &bundled.id).await
}

/// The installed pack with this ID, checked, and what it was checked against.
pub(crate) async fn open(sources: Sources<'_>, id: &str) -> Result<(Pack, Trust), EngineError> {
    let Sources {
        folders,
        bundled,
        listed,
        ..
    } = sources;
    if listed.revoked.iter().any(|revoked| revoked == id) {
        return Err(EngineError::PackRevoked { pack: id.into() });
    }
    let trust = trust(sources).await;
    let pack = if id == bundled.id {
        bundled::install(folders, bundled).await?
    } else {
        load(&folders.installed, id, &trust).await?
    };
    Ok((pack, trust))
}

async fn trust(sources: Sources<'_>) -> Trust {
    let Sources {
        database,
        bundled,
        listed,
        ..
    } = sources;
    let mut packs = vec![bundled.trusted()];
    // Under the ID of this build's pack only its own files count.
    packs.extend(
        listed
            .packs
            .iter()
            .filter(|pack| pack.id != bundled.id)
            .cloned(),
    );
    let mut accepted = or_default(database.accepted_scripts().await);
    accepted.retain(|script| !listed.revoked_scripts.contains(script));
    Trust { packs, accepted }
}

async fn load(packs: &Path, id: &str, trust: &Trust) -> Result<Pack, EngineError> {
    let invalid = |reason: &str| EngineError::PackInvalid {
        pack: id.into(),
        reason: reason.into(),
    };
    let mut parts = Path::new(id).components();
    if !matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(_)), None)
    ) {
        return Err(invalid("not the name of a folder"));
    }
    let pack = Pack::load(packs.join(id)).await?;
    if pack.info.id != id {
        return Err(invalid("pack.json belongs to another pack"));
    }
    pack.verify(trust).await?;
    Ok(pack)
}

/// Finds out how the pack runs, by its bridge's offline self-test. `launcher` is None when
/// there is no shell, which says nothing about the pack.
pub(crate) async fn prepare(
    database: &Database,
    pack: Pack,
    trust: Trust,
    launcher: Option<Launcher>,
    force_fallback: bool,
) -> Active {
    let marked = or_default(database.pack(&pack.info.id).await)
        // The mark belongs to these two files. With others the test runs again.
        .is_some_and(|row| {
            row.fallback_only
                && row.ani_cli_sha256 == pack.info.ani_cli_sha256
                && row.bridge_sha256 == pack.info.bridge_sha256
        });
    let is_limited = marked || pack.bridge().is_none();
    let mut active = Active {
        forced: force_fallback && !is_limited,
        mode: if is_limited || force_fallback {
            EngineMode::Fallback
        } else {
            EngineMode::Bridge
        },
        mode_scope: pack.info.mode_scope,
        user_agent: user_agent(&pack).await,
        pack,
        trust,
    };
    if active.mode == EngineMode::Bridge
        && let Some(launcher) = launcher
    {
        let bridge = Bridge {
            launcher,
            pack: active.pack.clone(),
        };
        match bridge.selftest(&CancellationToken::new()).await {
            Ok(test) => {
                active.user_agent = Some(test.user_agent);
                if test.mode_scope != active.mode_scope {
                    // The one that is always right.
                    active.mode_scope = ModeScope::All;
                }
            }
            Err(BridgeFailure::Mismatch) => {
                let pack = &active.pack.info.id;
                tracing::warn!(%pack, "the bridge does not fit the script, switching to fallback mode");
                active.mode = EngineMode::Fallback;
            }
            // A missing program or a slow machine. The next operation tells the user.
            Err(failure) => {
                let error = EngineError::from(failure);
                tracing::warn!(%error, "the bridge's self-test did not finish");
            }
        }
    }
    active
}

/// Marks the pack as the one in use.
pub(crate) async fn activate(database: &Database, mut active: Active) -> Active {
    if or_default(database.activate_pack(&row(&active)).await) {
        // An operation may have found the mismatch while the self-test ran.
        active.mode = EngineMode::Fallback;
        active.forced = false;
    }
    tracing::info!(pack = %active.pack.info.id, mode = ?active.mode, "engine ready");
    active
}

async fn user_agent(pack: &Pack) -> Option<String> {
    let script = pack.script();
    let text =
        blocking(move || std::fs::read(script).map_err(|error| EngineError::internal(&error)))
            .await
            .ok()?;
    fallback_parser::user_agent(&String::from_utf8_lossy(&text))
}

fn row(active: &Active) -> PackRow {
    let info = &active.pack.info;
    PackRow {
        id: info.id.clone(),
        ani_cli_version: info.ani_cli_version.clone(),
        ani_cli_sha256: info.ani_cli_sha256.clone(),
        provider: info.provider.clone(),
        bridge_protocol: info.bridge_protocol,
        bridge_sha256: info.bridge_sha256.clone(),
        origin: info.origin.name().into(),
        // What was forced on this run must not stay with the pack.
        fallback_only: active.mode == EngineMode::Fallback && !active.forced,
        mode_scope: info
            .bridge_sha256
            .as_ref()
            .map(|_| active.mode_scope.name().into()),
        installed_at: unix_now(),
    }
}
