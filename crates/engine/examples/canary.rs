// SPDX-License-Identifier: GPL-3.0-or-later
//! `npm run canary [-- <pack folder>]`: the engine's self-test and a second resolve for dub,
//! in bridge mode and in fallback mode, and a table of what happened (docs/15-testing.md,
//! Live check).
//!
//! IT CONTACTS THE SOURCE. Run by hand only: never by CI, a test, a script or an agent.
//!
//! Without a folder it runs the pack of this build (`npm run engine:fetch`). A folder given
//! to it is run on the word of its own pack.json, so only give it one you made.

#![allow(clippy::print_stdout)] // The table is what the program is for.

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, Mode, SourceShow};
use moonreel_common::time::unix_now;
use moonreel_engine::bundled::PackFolders;
use moonreel_engine::env::EngineEnv;
use moonreel_engine::pack::{Bundled, Pack};
use moonreel_engine::runner::ProcessRunner;
use moonreel_engine::service::{EngineParts, EngineService};
use moonreel_engine::{Engine, EngineError, EngineMode, Operation, SearchOpts, Shows, StepOutcome};
use moonreel_storage::{Database, PackRow};
use moonreel_tools::discovery::Discovery;
use moonreel_tools::process::Processes;

/// The pack to check: its list, and the folder that holds the pack's folder.
async fn pack(argument: Option<OsString>) -> Result<(Bundled, PathBuf), Box<dyn Error>> {
    let built = Bundled::read()?;
    let Some(folder) = argument.map(PathBuf::from) else {
        let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/bundled");
        return Ok((built, resources));
    };
    let folder = std::path::absolute(folder)?;
    let info = Pack::load(folder.clone()).await?.info;
    let parent = folder.parent().filter(|_| folder.ends_with(&info.id));
    let list = Bundled::describing(&info, built.selftest_title);
    let (Some(parent), Some(list)) = (parent, list) else {
        return Err("not the folder of a pack with a bridge, named after its id".into());
    };
    Ok((list, parent.to_owned()))
}

/// An engine with an empty database of its own, so that nothing is answered from earlier.
async fn engine(
    work: &Path,
    bundled: &Bundled,
    resources: &Path,
    mode: EngineMode,
) -> Result<EngineService, Box<dyn Error>> {
    let database = Database::open(&work.join("canary.db")).await?;
    // The mark a bridge mismatch leaves is how a pack is run in fallback mode.
    if mode == EngineMode::Fallback {
        database
            .activate_pack(&PackRow {
                id: bundled.id.clone(),
                ani_cli_version: bundled.ani_cli_version.clone(),
                ani_cli_sha256: bundled.ani_cli.sha256.clone(),
                provider: bundled.provider.clone(),
                bridge_protocol: Some(bundled.bridge.protocol),
                bridge_sha256: Some(bundled.bridge.sha256.clone()),
                origin: "bundled".into(),
                fallback_only: true,
                mode_scope: None,
                installed_at: unix_now(),
            })
            .await?;
    }
    let inherited: BTreeMap<String, OsString> = std::env::vars_os()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value)))
        .collect();
    let env = EngineEnv {
        inherited,
        home: std::env::home_dir().ok_or("there is no home folder")?,
        scratch: work.join("scratch"),
        ..EngineEnv::default()
    };
    let discovery = Discovery::new(
        Processes::default(),
        std::env::var_os("PATH").unwrap_or_default(),
        env.build(None)?,
        work.join("scratch"),
        HashMap::new(),
    );
    Ok(EngineService::start(EngineParts {
        runner: Arc::new(ProcessRunner::default()),
        database,
        discovery: Arc::new(discovery),
        env,
        folders: PackFolders {
            resources: resources.to_owned(),
            installed: work.join("packs"),
        },
        bundled: bundled.clone(),
        shows: Arc::new(NoCatalog),
    })
    .await)
}

/// The canary asks nobody but the source.
struct NoCatalog;

#[async_trait]
impl Shows for NoCatalog {
    async fn titles(&self, _: AnilistId) -> Vec<String> {
        Vec::new()
    }

    async fn find(&self, _: AnilistId, _: &[String]) -> Option<usize> {
        None
    }

    async fn correct(&self, _: AnilistId, _: AnilistId, _: &SourceShow) {}
}

fn name(mode: EngineMode) -> &'static str {
    match mode {
        EngineMode::Bridge => "bridge",
        EngineMode::Fallback => "fallback",
    }
}

/// Gives false for a step that failed.
fn row(mode: EngineMode, step: &str, error: Option<&EngineError>, took: Duration) -> bool {
    let outcome = error.map_or("ok", EngineError::code);
    let seconds = took.as_secs_f64();
    println!(
        "{:<9} {step:<13} {outcome:<28} {seconds:>6.1} s",
        name(mode)
    );
    if let Some(error) = error {
        println!("          {error}");
    }
    error.is_none()
}

/// The show and the episode the self-test used, from what it left in the caches, and then
/// the one request it does not make: the dub links.
async fn resolve_dub(engine: &EngineService, title: &str) -> Result<(), EngineError> {
    let opts = SearchOpts {
        mode: Mode::Sub,
        exact: false,
    };
    let shows = engine.search(title, opts).await?;
    let show = shows.first().ok_or(EngineError::NoEpisodes)?;
    let episodes = engine
        .episodes(show.anilist_id, &show.source_ref, Mode::Sub)
        .await?;
    let first = episodes.first().ok_or(EngineError::NoEpisodes)?;
    engine
        .resolve(show.anilist_id, &show.source_ref, first, Mode::Dub)
        .await?;
    Ok(())
}

/// Gives false when a step failed or did not run.
async fn check(engine: &EngineService, title: &str, mode: EngineMode) -> bool {
    if engine.status().mode != Some(mode) {
        println!("{:<9} the pack does not run in this mode", name(mode));
        return false;
    }
    let mut passed = true;
    let health = engine.self_test().await;
    for step in &health.steps {
        let name = match step.operation {
            Operation::Selftest => "selftest",
            Operation::Search => "search",
            Operation::Episodes => "episodes",
            Operation::Resolve => "resolve (sub)",
        };
        let error = match &step.outcome {
            StepOutcome::Passed => None,
            StepOutcome::Failed(error) => Some(error),
        };
        passed &= row(mode, name, error, step.took);
    }
    if passed {
        let started = Instant::now();
        let result = resolve_dub(engine, title).await;
        passed = row(
            mode,
            "resolve (dub)",
            result.err().as_ref(),
            started.elapsed(),
        );
    }
    passed
}

#[tokio::main]
async fn main() -> Result<ExitCode, Box<dyn Error>> {
    let (bundled, resources) = pack(std::env::args_os().nth(1)).await?;
    println!("pack {}\n", bundled.id);
    println!(
        "{:<9} {:<13} {:<28} {:>8}",
        "mode", "step", "outcome", "took"
    );
    let mut passed = true;
    for mode in [EngineMode::Bridge, EngineMode::Fallback] {
        let work = tempfile::TempDir::new()?;
        let engine = engine(work.path(), &bundled, &resources, mode).await?;
        passed &= check(&engine, &bundled.selftest_title, mode).await;
    }
    Ok(if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
