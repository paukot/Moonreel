// SPDX-License-Identifier: GPL-3.0-or-later

//! Which pack the canary checks. Contacts nothing and runs nothing.

use std::error::Error;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use moonreel_common::time::unix_now;
use moonreel_engine::pack::{Bundled, ListedPack, Pack, PackInfo, PackList, PackOrigin, Trust};
use moonreel_storage::PackRow;

pub struct Chosen {
    pub info: PackInfo,
    pub bundled: Bundled,
    /// The folder that holds the folder of the bundled pack.
    pub resources: PathBuf,
    pub listed: PackList,
    /// The folder of a pack that is not the bundled one.
    pub installed: Option<PathBuf>,
}

/// The pack of this build, or the one in the folder given.
pub async fn choose(argument: Option<OsString>) -> Result<Chosen, Box<dyn Error>> {
    let built = Bundled::read()?;
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/bundled");
    let Some(folder) = argument.map(PathBuf::from) else {
        let info = Pack::load(resources.join(&built.id)).await?.info;
        return Ok(Chosen {
            info,
            bundled: built,
            resources,
            listed: PackList::default(),
            installed: None,
        });
    };

    let folder = std::path::absolute(folder)?;
    let pack = Pack::load(folder.clone()).await?;
    let info = pack.info.clone();
    let parent = folder
        .parent()
        .filter(|_| folder.ends_with(&info.id))
        .ok_or("the folder has to be named after the pack's id")?;
    let listed = ListedPack {
        id: info.id.clone(),
        ani_cli_sha256: info.ani_cli_sha256.clone(),
        bridge_sha256: info.bridge_sha256.clone(),
        selftest_title: built.selftest_title.clone(),
    };
    let trust = Trust {
        packs: vec![listed.clone()],
        accepted: Vec::new(),
    };
    pack.verify(&trust).await?;
    match info.origin {
        PackOrigin::Bundled => Ok(Chosen {
            bundled: Bundled::describing(&info, built.selftest_title)
                .ok_or("a bundled pack needs a bridge and a complete pack.json")?,
            info,
            resources: parent.to_owned(),
            listed: PackList::default(),
            installed: None,
        }),
        PackOrigin::Signed if info.id == built.id => {
            Err("this is the pack of this build: run the canary without a folder".into())
        }
        PackOrigin::Signed => Ok(Chosen {
            info,
            bundled: built,
            resources,
            listed: PackList {
                packs: vec![listed],
                ..PackList::default()
            },
            installed: Some(folder),
        }),
        PackOrigin::Untested => Err("an untested pack is tried in the app".into()),
    }
}

impl Chosen {
    /// The row that makes the engine start with this pack. A mark that the bridge does not fit
    /// is how a pack is run in fallback mode.
    pub fn row(&self, fallback_only: bool) -> PackRow {
        let info = &self.info;
        PackRow {
            id: info.id.clone(),
            ani_cli_version: info.ani_cli_version.clone(),
            ani_cli_sha256: info.ani_cli_sha256.clone(),
            provider: info.provider.clone(),
            bridge_protocol: info.bridge_protocol,
            bridge_sha256: info.bridge_sha256.clone(),
            origin: info.origin.name().into(),
            fallback_only,
            mode_scope: None,
            installed_at: unix_now(),
        }
    }

    /// Copies a pack that is not the bundled one to where the engine looks for it.
    pub fn install(&self, packs: &Path) -> std::io::Result<()> {
        let Some(folder) = &self.installed else {
            return Ok(());
        };
        let target = packs.join(&self.info.id);
        std::fs::create_dir_all(&target)?;
        for file in std::fs::read_dir(folder)? {
            let file = file?;
            std::fs::copy(file.path(), target.join(file.file_name()))?;
        }
        Ok(())
    }
}
