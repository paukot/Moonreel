// SPDX-License-Identifier: GPL-3.0-or-later

//! The environment of an engine run: exactly the table of docs/04-engine-ani-cli.md,
//! Environment. Nothing is inherited, so an `ANI_CLI_*` of the user's shell has no effect.

use std::collections::BTreeMap;
use std::env::{JoinPathsError, join_paths, split_paths};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub const PROXY_VARIABLES: [&str; 8] = [
    "http_proxy",
    "https_proxy",
    "all_proxy",
    "no_proxy",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
];

#[derive(Debug, Clone, Default)]
pub struct EngineEnv {
    /// The variables Moonreel itself was started with.
    pub inherited: BTreeMap<String, OsString>,
    pub home: PathBuf,
    /// Working directory, history folder and place for temporary files.
    pub scratch: PathBuf,
    /// The folder of the managed curl-impersonate, if it is installed.
    pub curl_impersonate: Option<PathBuf>,
    /// The folder of the shell runtime's programs, where that is not on `PATH`.
    pub runtime: Option<PathBuf>,
    /// The setting `network.proxy`.
    pub proxy: String,
}

/// What only a fallback run has.
#[derive(Debug, Clone, Copy)]
pub struct Capture<'a> {
    /// The folder of the menu stand-ins.
    pub shims: &'a Path,
    pub file: &'a Path,
}

impl EngineEnv {
    /// Windows usually calls it `Path`. The proxy variables are left alone: elsewhere
    /// `http_proxy` and `HTTP_PROXY` are two variables, and curl ignores the second.
    pub fn users_path(&self) -> Option<&OsString> {
        self.inherited.get("PATH").or_else(|| {
            self.inherited
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("PATH"))
                .map(|(_, value)| value)
        })
    }

    /// `capture` is None in bridge mode. Fails when a folder cannot be part of a `PATH`.
    pub fn build(
        &self,
        capture: Option<Capture<'_>>,
    ) -> Result<Vec<(OsString, OsString)>, JoinPathsError> {
        let own = [
            capture.map(|capture| capture.shims.to_owned()),
            self.curl_impersonate.clone(),
            self.runtime.clone(),
        ];
        let users = self.users_path().cloned().unwrap_or_default();
        // An empty entry would mean the working directory.
        let users = split_paths(&users).filter(|folder| !folder.as_os_str().is_empty());
        let path = join_paths(own.into_iter().flatten().chain(users))?;

        let mut env: Vec<(OsString, OsString)> = Vec::new();
        let mut set = |name: &str, value: OsString| env.push((name.into(), value));
        set("PATH", path);
        set("HOME", self.home.clone().into());
        set("TMPDIR", self.scratch.clone().into());
        // Git for Windows makes the `TEMP` of the user's first shell the `/tmp` of all of
        // them, so it must not be a folder that goes away.
        set(
            "TEMP",
            self.inherited
                .get("TEMP")
                .filter(|folder| !folder.is_empty())
                .cloned()
                .unwrap_or_else(|| self.scratch.clone().into()),
        );
        set(
            "LANG",
            self.inherited
                .get("LANG")
                .filter(|lang| !lang.is_empty())
                .cloned()
                .unwrap_or_else(|| "C.UTF-8".into()),
        );
        set("TERM", "dumb".into());
        set("ANI_CLI_HIST_DIR", self.scratch.clone().into());
        if let Some(capture) = capture {
            set("ANI_CLI_PLAYER", "debug".into());
            set("MOONREEL_CAPTURE", capture.file.into());
        }
        if self.proxy.is_empty() {
            for name in PROXY_VARIABLES {
                if let Some(value) = self.inherited.get(name) {
                    set(name, value.clone());
                }
            }
        } else {
            // Alone: curl prefers http_proxy and https_proxy to all_proxy.
            set("all_proxy", self.proxy.clone().into());
        }
        Ok(env)
    }
}
