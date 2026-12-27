// SPDX-License-Identifier: GPL-3.0-or-later

//! Where Moonreel's things are on this system, for what works on its files as a whole.

use std::path::PathBuf;

use moonreel_common::paths::AppPaths;

#[derive(Debug, Clone)]
pub struct Folders {
    pub paths: AppPaths,
    pub home: Option<PathBuf>,
}
