// SPDX-License-Identifier: GPL-3.0-or-later

//! Tries an installed pack at the source beside the one in use (docs/12-updates.md, The test
//! of a new pack).

use moonreel_common::ids::{Mode, SourceRefKind, SourceShow};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::{EngineService, missing, released, wrong_kind};
use crate::bridge::BridgeFailure;
use crate::error::EngineError;
use crate::fallback::Place;
use crate::health::Entry;
use crate::link_choice;
use crate::select::{self, Active};
use crate::types::{EngineHealth, EngineMode, HealthStep, Operation, StepOutcome};

/// Why a trial ended early.
enum Stopped {
    /// The bridge does not fit the script. What it has found is of no use in the other mode.
    Mismatch,
    /// The last step says why.
    Failed,
}

/// One pack in one mode, and what happened so far.
struct Trial<'a> {
    engine: &'a EngineService,
    active: &'a Active,
    title: &'a str,
    steps: Vec<HealthStep>,
}

impl EngineService {
    /// Asks the source for one show, its episodes and the links of one of them. Each request
    /// takes its turn behind those of the user. Nothing is kept but rows of the health log,
    /// and nothing changes for the pack in use.
    pub async fn test_pack(&self, id: &str) -> EngineHealth {
        let started = Instant::now();
        let mut active = match self.open(id).await {
            Ok(active) => active,
            Err(error) => {
                return EngineHealth {
                    mode: None,
                    steps: vec![HealthStep {
                        operation: Operation::Selftest,
                        outcome: StepOutcome::Failed(error),
                        took: started.elapsed(),
                    }],
                };
            }
        };
        loop {
            let mut trial = Trial {
                engine: self,
                active: &active,
                title: self.selftest_title(&active),
                steps: Vec::new(),
            };
            let result = trial.run().await;
            let steps = trial.steps;
            if active.mode == EngineMode::Bridge && matches!(result, Err(Stopped::Mismatch)) {
                active.mode = EngineMode::Fallback;
                continue;
            }
            return EngineHealth {
                mode: Some(active.mode),
                steps,
            };
        }
    }

    async fn open(&self, id: &str) -> Result<Active, EngineError> {
        let (pack, trust) = select::open(self.sources(&self.listed()), id).await?;
        let launcher = self.launcher(&trust, false).await?;
        let forced = self.parts.force_fallback;
        Ok(select::prepare(&self.parts.database, pack, trust, Some(launcher), forced).await)
    }
}

impl Trial<'_> {
    async fn run(&mut self) -> Result<(), Stopped> {
        let (engine, active, title) = (self.engine, self.active, self.title);
        let cancel = CancellationToken::new();
        let show = self
            .step(Operation::Search, async {
                let shows = match active.mode {
                    EngineMode::Bridge => {
                        let bridge = engine.bridge(active, false).await?;
                        bridge.search(title, Mode::Sub, &cancel).await?
                    }
                    EngineMode::Fallback => {
                        let fallback = engine.fallback(active, false).await?;
                        fallback.search(title, Mode::Sub, &cancel).await?.shows
                    }
                };
                Ok(shows.into_iter().next().ok_or_else(|| missing("show"))?)
            })
            .await?;
        let episodes = self
            .step(Operation::Episodes, async {
                let list = match &show.source_ref.kind {
                    SourceRefKind::Bridge { token } => {
                        let bridge = engine.bridge(active, false).await?;
                        bridge.episodes(token, Mode::Sub, &cancel).await?
                    }
                    SourceRefKind::Fallback { .. } => {
                        let fallback = engine.fallback(active, false).await?;
                        fallback.episodes(place(&show)?, Mode::Sub, &cancel).await?
                    }
                };
                Ok(released(list)?)
            })
            .await?;
        self.step(Operation::Resolve, async {
            let episode = episodes.first().ok_or_else(|| missing("episode"))?;
            let mut resolved = match &show.source_ref.kind {
                SourceRefKind::Bridge { token } => {
                    let bridge = engine.bridge(active, false).await?;
                    let mut known = episodes.clone();
                    bridge
                        .resolve(token, episode, Mode::Sub, &mut known, &cancel)
                        .await?
                }
                SourceRefKind::Fallback { .. } => {
                    let fallback = engine.fallback(active, false).await?;
                    fallback
                        .resolve(place(&show)?, episode, Mode::Sub, &cancel)
                        .await?
                }
            };
            link_choice::only_web(&mut resolved.links);
            if resolved.links.is_empty() {
                return Err(EngineError::NoValidSources.into());
            }
            Ok(())
        })
        .await
    }

    async fn step<T>(
        &mut self,
        operation: Operation,
        run: impl Future<Output = Result<T, BridgeFailure>>,
    ) -> Result<T, Stopped> {
        let started = Instant::now();
        let result = run.await;
        let took = started.elapsed();
        if matches!(result, Err(BridgeFailure::Mismatch)) {
            return Err(Stopped::Mismatch);
        }
        let result = result.map_err(EngineError::from);
        self.engine
            .health
            .log(Entry {
                operation,
                pack: &self.active.pack.info.id,
                mode: self.active.mode,
                show: self.title,
                error: result.as_ref().err(),
                took,
                repeats: false,
            })
            .await;
        let (outcome, value) = match result {
            Ok(value) => (StepOutcome::Passed, Ok(value)),
            Err(error) => (StepOutcome::Failed(error), Err(Stopped::Failed)),
        };
        self.steps.push(HealthStep {
            operation,
            outcome,
            took,
        });
        value
    }
}

fn place(show: &SourceShow) -> Result<Place<'_>, EngineError> {
    match &show.source_ref.kind {
        SourceRefKind::Fallback {
            query,
            index,
            title,
        } => Ok(Place {
            query,
            index: *index,
            title,
            id: show.anilist_id,
        }),
        SourceRefKind::Bridge { .. } => Err(wrong_kind()),
    }
}
