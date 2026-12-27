// SPDX-License-Identifier: GPL-3.0-or-later
//! `npm run canary [-- <pack folder>]`: the engine's self-test and a second resolve for dub,
//! in bridge mode and in fallback mode, and a table of what happened (docs/15-testing.md,
//! Live check).
//!
//! IT CONTACTS THE SOURCE. Run by hand only: never by CI, a test, a script or an agent.
//!
//! Without a folder it runs the pack of this build (`npm run engine:fetch`). The folder can
//! be one made like it, or that of a signed pack the app has installed. It is run on the word
//! of its own pack.json, so only give it one whose origin you know.

#![allow(clippy::print_stdout)] // The table is what the program is for.

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, Mode, SourceShow};
use moonreel_engine::bundled::PackFolders;
use moonreel_engine::env::EngineEnv;
use moonreel_engine::runner::ProcessRunner;
use moonreel_engine::service::{EngineParts, EngineService};
use moonreel_engine::{Engine, EngineError, EngineMode, Operation, SearchOpts, Shows, StepOutcome};
use moonreel_storage::Database;
use moonreel_tools::discovery::Discovery;
use moonreel_tools::process::Processes;

use crate::pack::{Chosen, choose};

mod pack;

/// An engine with an empty database of its own, so that nothing is answered from earlier.
async fn engine(
    work: &Path,
    pack: &Chosen,
    mode: EngineMode,
) -> Result<EngineService, Box<dyn Error>> {
    let database = Database::open(&work.join("canary.db")).await?;
    let packs = work.join("packs");
    pack.install(&packs)?;
    let row = pack.row(mode == EngineMode::Fallback);
    database.activate_pack(&row).await?;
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
    let engine = EngineService::start(EngineParts {
        runner: Arc::new(ProcessRunner::default()),
        database,
        discovery: Arc::new(discovery),
        env,
        folders: PackFolders {
            resources: pack.resources.clone(),
            installed: packs,
        },
        bundled: pack.bundled.clone(),
        listed: pack.listed.clone(),
        shows: Arc::new(NoCatalog),
        force_fallback: false,
    })
    .await;
    // The engine takes the bundled pack where another one cannot be used.
    if engine.active_pack().as_ref() != Some(&pack.info.id) {
        return Err(format!("the engine did not take {}", pack.info.id).into());
    }
    Ok(engine)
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
    let pack = choose(std::env::args_os().nth(1)).await?;
    println!("pack {}\n", pack.info.id);
    println!(
        "{:<9} {:<13} {:<28} {:>8}",
        "mode", "step", "outcome", "took"
    );
    let mut passed = true;
    for mode in [EngineMode::Bridge, EngineMode::Fallback] {
        if mode == EngineMode::Bridge && pack.info.bridge_sha256.is_none() {
            println!("bridge    this pack has none");
            continue;
        }
        let work = tempfile::TempDir::new()?;
        let engine = engine(work.path(), &pack, mode).await?;
        passed &= check(&engine, &pack.bundled.selftest_title, mode).await;
    }
    Ok(if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
