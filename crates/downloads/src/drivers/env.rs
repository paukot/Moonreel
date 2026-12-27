// SPDX-License-Identifier: GPL-3.0-or-later

//! The whole environment of a download tool: the table of docs/03-architecture.md, Process and
//! threading model.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use moonreel_engine::env::PROXY_VARIABLES;

type Env = Vec<(OsString, OsString)>;

#[derive(Debug, Clone, Default)]
pub struct ToolEnv {
    /// The variables Moonreel itself was started with.
    pub inherited: BTreeMap<String, OsString>,
    pub home: PathBuf,
    /// For temporary files. The packaged yt-dlp unpacks itself there.
    pub scratch: PathBuf,
}

/// The proxy is not one that ffmpeg can use. ffmpeg would connect without it and say nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProxyUnsupported;

impl ToolEnv {
    fn base(&self) -> Env {
        let mut env: Env = Vec::new();
        for name in ["PATH", "SystemRoot"] {
            // Windows writes the first one `Path`.
            let found = self
                .inherited
                .iter()
                .find(|(known, _)| known.eq_ignore_ascii_case(name));
            if let Some((_, value)) = found {
                env.push((name.into(), value.clone()));
            }
        }
        env.push(("HOME".into(), self.home.clone().into()));
        for name in ["TMPDIR", "TEMP"] {
            env.push((name.into(), self.scratch.clone().into()));
        }
        // Their messages are read, so they have to be the English ones.
        env.push(("LANG".into(), "C.UTF-8".into()));
        env
    }

    /// `proxy` is the setting `network.proxy`, here and below.
    pub fn for_ytdlp(&self, proxy: &str) -> Env {
        let mut env = self.base();
        if proxy.is_empty() {
            for name in PROXY_VARIABLES {
                if let Some(value) = self.inherited.get(name) {
                    env.push((name.into(), value.clone()));
                }
            }
        } else {
            env.push(("all_proxy".into(), proxy.into()));
        }
        env
    }

    /// ffmpeg takes a proxy from `http_proxy` alone, for every address, and only one that is
    /// written `http://`.
    pub fn for_ffmpeg(&self, proxy: &str) -> Result<Env, ProxyUnsupported> {
        let mut env = self.base();
        if let Some(proxy) = self.proxy_in_force(proxy)? {
            env.push(("http_proxy".into(), proxy.into()));
            if let Some(hosts) = self.no_proxy() {
                env.push(("no_proxy".into(), hosts));
            }
        }
        Ok(env)
    }

    /// The environment of a run that opens nothing but files.
    pub fn for_files(&self) -> Env {
        self.base()
    }

    /// Whether yt-dlp may hand a stream to ffmpeg, which would get the environment of yt-dlp.
    pub fn is_direct(&self, proxy: &str) -> bool {
        self.proxy_in_force(proxy) == Ok(None)
    }

    /// With several proxies in the environment, the one for `https`. One that ffmpeg cannot use
    /// stands for all: which addresses a stream leads to is not known before.
    fn proxy_in_force(&self, setting: &str) -> Result<Option<String>, ProxyUnsupported> {
        if !setting.is_empty() {
            return usable(setting).map(Some);
        }
        let set = [
            "https_proxy",
            "HTTPS_PROXY",
            "all_proxy",
            "ALL_PROXY",
            "http_proxy",
            "HTTP_PROXY",
        ];
        let mut first = None;
        for value in set.iter().filter_map(|name| self.inherited.get(*name)) {
            let value = value.to_str().ok_or(ProxyUnsupported)?.trim();
            if !value.is_empty() {
                let proxy = usable(value)?;
                first.get_or_insert(proxy);
            }
        }
        Ok(first)
    }

    fn no_proxy(&self) -> Option<OsString> {
        let named = |name| self.inherited.get(name).filter(|hosts| !hosts.is_empty());
        named("no_proxy").or_else(|| named("NO_PROXY")).cloned()
    }
}

/// As ffmpeg needs it written. Without a scheme it is an HTTP proxy, as curl reads it.
fn usable(proxy: &str) -> Result<String, ProxyUnsupported> {
    match proxy.split_once("://") {
        None => Ok(format!("http://{proxy}")),
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("http") => Ok(format!("http://{rest}")),
        Some(_) => Err(ProxyUnsupported),
    }
}
