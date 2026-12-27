// SPDX-License-Identifier: GPL-3.0-or-later

//! Keeps the installed copy of the bundled pack equal to the one of this build
//! (docs/12-updates.md, The bundled pack).

use std::path::{Path, PathBuf};

use moonreel_common::pack::STAGING_PREFIX;

use crate::error::EngineError;
use crate::pack::{Bundled, Pack, PackOrigin, Trust, blocking};

/// Where packs come from and where they go.
#[derive(Debug, Clone)]
pub struct PackFolders {
    /// The app's resource folder `engine/bundled`, with one folder per pack.
    pub resources: PathBuf,
    /// `<data>/engine/packs`.
    pub installed: PathBuf,
}

/// Gives the installed bundled pack. A copy that is missing, damaged or of another build is
/// replaced from the app's resources, which have to pass the same check. Nothing is taken
/// from a file whose checksum is wrong.
pub async fn install(folders: &PackFolders, bundled: &Bundled) -> Result<Pack, EngineError> {
    let trust = Trust {
        packs: vec![bundled.trusted()],
        accepted: Vec::new(),
    };
    let target = folders.installed.join(&bundled.id);
    let damage = match check(target.clone(), bundled, &trust).await {
        Ok(pack) => return Ok(pack),
        Err(error) => error,
    };

    let resource = folders.resources.join(&bundled.id);
    let is_there = tokio::fs::try_exists(&resource).await.unwrap_or(false);
    if !is_there {
        // A build without a pack. Then a damaged copy is the better news.
        let is_installed = tokio::fs::try_exists(&target).await.unwrap_or(false);
        return Err(if is_installed {
            damage
        } else {
            EngineError::NoPack
        });
    }
    let source = check(resource, bundled, &trust).await?;
    tracing::info!(pack = %bundled.id, reason = %damage, "installing the bundled pack");

    let installed = folders.installed.clone();
    let staged = blocking(move || {
        std::fs::create_dir_all(&installed)
            .and_then(|()| {
                let staged = tempfile::Builder::new()
                    .prefix(STAGING_PREFIX)
                    .tempdir_in(installed)?;
                source.copy_to(staged.path())?;
                Ok(staged)
            })
            .map_err(|error| EngineError::internal(&format!("bundled pack: {error}")))
    })
    .await?;
    // The copy is what will run, so it is the copy that has to pass.
    check(staged.path().to_owned(), bundled, &trust).await?;
    let place = target.clone();
    blocking(move || {
        replace(staged, &place)
            .map_err(|error| EngineError::internal(&format!("bundled pack: {error}")))
    })
    .await?;
    check(target, bundled, &trust).await
}

async fn check(folder: PathBuf, bundled: &Bundled, trust: &Trust) -> Result<Pack, EngineError> {
    let pack = Pack::load(folder).await?;
    if !bundled.is_described_by(&pack.info) {
        return Err(EngineError::PackInvalid {
            pack: bundled.id.clone(),
            reason: "pack.json is not the one of this build".into(),
        });
    }
    pack.verify(trust).await?;
    Ok(pack)
}

fn replace(staged: tempfile::TempDir, target: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(target) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    std::fs::rename(staged.path(), target)?;
    // Its old place is empty now.
    let _ = staged.keep();
    Ok(())
}

/// Removes the bundled packs of other builds. Their checksums left with those builds, so
/// nothing can vouch for them any more. Every other folder stays.
pub async fn remove_others(folders: &PackFolders, bundled: &Bundled) -> Result<(), EngineError> {
    let mut entries = match tokio::fs::read_dir(&folders.installed).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(EngineError::internal(&error)),
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let is_folder = entry.file_type().await.is_ok_and(|found| found.is_dir());
        if !is_folder || entry.file_name() == bundled.id.as_str() {
            continue;
        }
        let Ok(pack) = Pack::load(entry.path()).await else {
            continue;
        };
        if pack.info.origin == PackOrigin::Bundled {
            tracing::info!(pack = %pack.info.id, "removing the bundled pack of another build");
            tokio::fs::remove_dir_all(entry.path())
                .await
                .map_err(|error| EngineError::internal(&error))?;
        }
    }
    Ok(())
}
