// SPDX-License-Identifier: GPL-3.0-or-later

//! For tests that run shell scripts.

use std::path::{Path, PathBuf};

use moonreel_engine::env::EngineEnv;
use moonreel_engine::launcher::Shell;
use tempfile::TempDir;

/// With this variable set, a shell that is not installed fails the test.
const REQUIRE_SHELLS: &str = "MOONREEL_REQUIRE_SHELLS";

const SHELLS: &[(&str, &[&str])] = if cfg!(windows) {
    &[(r"C:\Program Files\Git\usr\bin\sh.exe", &[])]
} else if cfg!(target_os = "macos") {
    &[("/bin/sh", &[])]
} else {
    &[("dash", &[]), ("bash", &["--posix"]), ("busybox", &["sh"])]
};

pub fn shells() -> Vec<Shell> {
    let mut found = Vec::new();
    for (name, args) in SHELLS {
        match which::which(name) {
            Ok(program) => found.push(Shell {
                program,
                args: args.iter().map(Into::into).collect(),
            }),
            Err(_) if std::env::var_os(REQUIRE_SHELLS).is_some() => {
                panic!("{name} is not installed")
            }
            Err(_) => eprintln!("skipped: {name} is not installed"),
        }
    }
    found
}

pub fn engine_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine")
}

pub fn environment(shell: &Shell, scratch: &TempDir) -> EngineEnv {
    let inherited = ["PATH", "TEMP"]
        .into_iter()
        .filter_map(|name| Some((name.to_owned(), std::env::var_os(name)?)))
        .collect();
    EngineEnv {
        inherited,
        home: scratch.path().to_owned(),
        scratch: scratch.path().to_owned(),
        // Git for Windows keeps the other programs beside its shell, but not on PATH.
        runtime: cfg!(windows).then(|| shell.program.parent().unwrap().to_owned()),
        ..EngineEnv::default()
    }
}
