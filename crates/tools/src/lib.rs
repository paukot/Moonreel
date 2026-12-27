// SPDX-License-Identifier: GPL-3.0-or-later

//! The external programs Moonreel needs: finding them, checking their version and running
//! them to the end (docs/11-platforms-and-packaging.md, Tools).

#[cfg(feature = "managed")]
pub mod archive;
pub mod discovery;
pub mod distro;
pub mod launch;
pub mod managed;
pub mod process;
pub mod setup;
pub mod users_env;
pub mod version;
