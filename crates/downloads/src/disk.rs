// SPDX-License-Identifier: GPL-3.0-or-later

//! How much room there is, and how much an episode will take (docs/06-downloads.md, Free space).

use std::io;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use moonreel_common::ids::QualityPref;
use serde::Serialize;
use ts_rs::TS;

/// Both in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    pub free: u64,
    pub needed: u64,
}

/// What `downloads_estimate` answers, before anything is added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Estimate {
    pub needed_bytes: u64,
    /// None when the system does not say.
    pub free_bytes: Option<u64>,
    /// With the free space that is to stay (`downloads.min_free_space`). True when it is not
    /// known.
    pub fits: bool,
}

#[async_trait]
pub trait Disk: Send + Sync {
    /// The bytes that can be written where `folder` is or will be. None when nobody knows.
    async fn free(&self, folder: &Path) -> Option<u64>;
}

pub struct SystemDisk;

#[async_trait]
impl Disk for SystemDisk {
    async fn free(&self, folder: &Path) -> Option<u64> {
        let folder = folder.to_owned();
        let looked = tokio::task::spawn_blocking(move || free_space(&folder)).await;
        match looked.unwrap_or_else(|error| Err(io::Error::other(error))) {
            Ok(free) => Some(free),
            Err(error) => {
                tracing::warn!(kind = ?error.kind(), "the free space is not known");
                None
            }
        }
    }
}

/// The bytes that can be written where `folder` is or will be. Blocks.
pub fn free_space(folder: &Path) -> io::Result<u64> {
    let mut folder: PathBuf = folder.into();
    loop {
        match fs4::available_space(&folder) {
            // It is made when the first download needs it.
            Err(error) if error.kind() == io::ErrorKind::NotFound && folder.pop() => {}
            found => return found,
        }
    }
}

/// About what an episode takes. `seconds` is how long it is, as far as anybody knows.
pub(crate) fn estimate(quality: QualityPref, seconds: Option<f64>) -> u64 {
    const USUAL: f64 = 24.0 * 60.0;
    let megabytes: u32 = match quality {
        QualityPref::Best => 600,
        QualityPref::Worst => 120,
        QualityPref::Height(height) => match height {
            0..=360 => 120,
            361..=480 => 180,
            481..=720 => 320,
            _ => 600,
        },
    };
    let share = seconds.map_or(1.0, |seconds| seconds.clamp(60.0, 6.0 * 3600.0) / USUAL);
    // At most nine thousand.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let megabytes = (f64::from(megabytes) * share) as u64;
    megabytes * 1_000_000
}
