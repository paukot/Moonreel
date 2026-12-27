// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

//! Bridge mode with a fake runner: what is started, and what its end means.

use std::collections::VecDeque;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use moonreel_common::ids::{EpisodeNumber, Mode};
use moonreel_engine::EngineError;
use moonreel_engine::bridge::{Bridge, BridgeFailure};
use moonreel_engine::env::EngineEnv;
use moonreel_engine::launcher::{Launcher, Shell};
use moonreel_engine::limits::Limits;
use moonreel_engine::pack::{ListedPack, Pack, Trust};
use moonreel_engine::runner::Runner;
use moonreel_tools::process::{Arg, Output, Process, ProcessError};
use serde_json::json;
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

type Answer = Result<Output, ProcessError>;

#[derive(Default)]
struct FakeRunner {
    answers: Mutex<VecDeque<Answer>>,
    started: Mutex<Vec<Process>>,
}

#[async_trait]
impl Runner for FakeRunner {
    async fn run(&self, process: Process, _: &CancellationToken) -> Answer {
        self.started.lock().unwrap().push(process);
        self.answers.lock().unwrap().pop_front().unwrap()
    }
}

struct Fixture {
    folder: TempDir,
    runner: Arc<FakeRunner>,
    bridge: Bridge,
}

impl Fixture {
    async fn new(answers: impl IntoIterator<Item = Answer>) -> Self {
        let folder = TempDir::new().unwrap();
        let text = "#!/bin/sh\n";
        let sha256 = hex::encode(Sha256::digest(text));
        let description = json!({
            "id": "1-made-up-1", "ani_cli_version": "1", "ani_cli_sha256": sha256,
            "provider": "made-up", "bridge_protocol": 1, "bridge_sha256": sha256,
            "mode_scope": "links", "origin": "signed", "installed_at": "2026-12-26T00:00:00Z"
        });
        for (name, text) in [
            ("ani-cli", text),
            ("moonreel-bridge.sh", text),
            ("pack.json", &description.to_string()),
        ] {
            std::fs::write(folder.path().join(name), text).unwrap();
        }
        let runner = Arc::new(FakeRunner {
            answers: Mutex::new(answers.into_iter().collect()),
            started: Mutex::default(),
        });
        let bridge = Bridge {
            launcher: Launcher {
                runner: runner.clone(),
                limits: Arc::new(Limits::default()),
                shell: Shell {
                    program: "/bin/sh".into(),
                    args: vec!["--posix".into()],
                },
                env: EngineEnv {
                    scratch: folder.path().join("cache/scratch"),
                    ..EngineEnv::default()
                },
                trust: Trust {
                    packs: vec![ListedPack {
                        id: "1-made-up-1".into(),
                        ani_cli_sha256: sha256.clone(),
                        bridge_sha256: Some(sha256),
                        selftest_title: String::new(),
                    }],
                    accepted: Vec::new(),
                },
                typed: true,
            },
            pack: Pack::load(folder.path().to_owned()).await.unwrap(),
        };
        Self {
            folder,
            runner,
            bridge,
        }
    }

    fn started(&self) -> Vec<Process> {
        self.runner.started.lock().unwrap().clone()
    }

    async fn resolve(
        &self,
        episode: &str,
        known: &mut Vec<EpisodeNumber>,
    ) -> Result<usize, BridgeFailure> {
        let episode = EpisodeNumber(episode.into());
        self.bridge
            .resolve("t", &episode, Mode::Dub, known, &CancellationToken::new())
            .await
            .map(|resolved| resolved.links.len())
    }
}

fn exit(code: i32, stdout: &str, stderr: &str) -> Answer {
    Ok(Output {
        code: Some(code),
        stdout: stdout.into(),
        stderr: stderr.into(),
    })
}

fn numbers(list: &[&str]) -> Vec<EpisodeNumber> {
    list.iter()
        .map(|number| EpisodeNumber((*number).into()))
        .collect()
}

const HEADER: &str = "MRB\t1\tlinks\t1\n";
const ONE_LINK: &str =
    "MRB\t1\tlinks\t1\nL\t720p\tA\thttps://example.invalid/a.m3u8\t\t\t1\t\t\nEND\t1\n";

#[tokio::test(start_paused = true)]
async fn a_search_starts_the_bridge_with_separate_arguments() {
    let fixture = Fixture::new([exit(0, "MRB\t1\tsearch\t1\nEND\t0\n", "")]).await;

    let query = "it's; $(rm) -U";
    let shows = fixture
        .bridge
        .search(query, Mode::Sub, &CancellationToken::new())
        .await;

    assert_eq!(shows, Ok(vec![]));
    let process = &fixture.started()[0];
    assert_eq!(process.program, PathBuf::from("/bin/sh"));
    assert_eq!(
        process.args,
        [
            Arg::plain("--posix"),
            Arg::plain(fixture.folder.path().join("moonreel-bridge.sh")),
            Arg::plain(fixture.folder.path().join("ani-cli")),
            Arg::plain("search"),
            Arg::Query(query.into()),
            Arg::plain("sub"),
        ]
    );
    // Made by the run: the user may empty the cache at any time.
    assert_eq!(process.folder, fixture.folder.path().join("cache/scratch"));
    assert!(process.folder.is_dir());
    assert_eq!(process.timeout, Duration::from_secs(20));
    assert_eq!(process.output_limit, 2 * 1024 * 1024);
}

#[tokio::test(start_paused = true)]
async fn a_blank_query_starts_nothing() {
    let fixture = Fixture::new([]).await;
    let shows = fixture
        .bridge
        .search("  ", Mode::Sub, &CancellationToken::new())
        .await;
    assert_eq!(shows, Ok(vec![]));
    assert!(fixture.started().is_empty());
}

#[tokio::test(start_paused = true)]
async fn the_exit_code_decides_before_the_output() {
    let blocked = "\u{1b}[1;31mBlocked by cloudflare.\u{1b}[0m\n";
    let table = [
        (exit(1, HEADER, blocked), "engine.cloudflare_blocked"),
        (exit(1, HEADER, ""), "engine.upstream_failed"),
        (exit(3, HEADER, ""), "engine.no_sources"),
        (exit(3, HEADER, "tput: not found\n"), "engine.no_sources"),
        (exit(3, HEADER, blocked), "engine.cloudflare_blocked"),
        (exit(64, "", ""), "engine.internal"),
        (exit(69, "", "missing: curl\n"), "engine.dependency_missing"),
        (exit(2, "", "syntax error"), "engine.upstream_failed"),
        (exit(0, HEADER, ""), "engine.parse_failed"),
        (
            exit(0, "MRB\t1\tlinks\t1\nEND\t0\n", ""),
            "engine.no_sources",
        ),
        (
            Err(ProcessError::Timeout(Duration::from_secs(45))),
            "engine.timeout",
        ),
        (Err(ProcessError::OutputTooLarge(9)), "engine.parse_failed"),
        (
            Err(ProcessError::Start {
                program: "/bin/sh".into(),
                source: io::ErrorKind::NotFound.into(),
            }),
            "engine.runtime_missing",
        ),
        (
            Err(ProcessError::Folder {
                folder: "/scratch".into(),
                source: io::ErrorKind::NotFound.into(),
            }),
            "engine.internal",
        ),
        (
            Err(ProcessError::Io(io::ErrorKind::BrokenPipe.into())),
            "engine.internal",
        ),
    ];
    for (answer, code) in table {
        let shown = format!("{answer:?}");
        let fixture = Fixture::new([answer]).await;
        let Err(BridgeFailure::Error(error)) = fixture.resolve("1", &mut numbers(&["1"])).await
        else {
            panic!("{shown}")
        };
        assert_eq!(error.code(), code, "{shown}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_mismatch_and_a_cancelled_run_can_be_told_from_a_failure() {
    for (answer, failure) in [
        (exit(70, "", ""), BridgeFailure::Mismatch),
        (Err(ProcessError::Cancelled), EngineError::Cancelled.into()),
    ] {
        let fixture = Fixture::new([answer]).await;
        let result = fixture.resolve("1", &mut numbers(&["1"])).await;
        assert_eq!(result, Err(failure));
    }
}

#[tokio::test(start_paused = true)]
async fn a_known_episode_is_resolved_at_once() {
    let fixture = Fixture::new([exit(0, ONE_LINK, "")]).await;

    assert_eq!(fixture.resolve("2", &mut numbers(&["1", "2"])).await, Ok(1));

    let args = &fixture.started()[0].args;
    let links = [
        Arg::plain("links"),
        Arg::Title("t".into()),
        Arg::plain("2"),
        Arg::plain("dub"),
    ];
    assert!(args.ends_with(&links), "{args:?}");
}

#[tokio::test(start_paused = true)]
async fn an_unknown_episode_is_looked_up_once() {
    let list = "MRB\t1\tepisodes\t1\nE\t1\nE\t2\nEND\t2\n";

    let fixture = Fixture::new([exit(0, list, ""), exit(0, ONE_LINK, "")]).await;
    let mut known = numbers(&["1"]);
    assert_eq!(fixture.resolve("2", &mut known).await, Ok(1));
    assert_eq!(known, numbers(&["1", "2"]));

    // The site would give links for this one too.
    let fixture = Fixture::new([exit(0, list, "")]).await;
    let mut known = Vec::new();
    let result = fixture.resolve("99999", &mut known).await;
    assert_eq!(result, Err(EngineError::InvalidEpisode.into()));
    assert_eq!(known, numbers(&["1", "2"]));
    assert_eq!(fixture.started().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_changed_pack_is_not_started() {
    let fixture = Fixture::new([]).await;
    std::fs::write(fixture.folder.path().join("ani-cli"), "#!/bin/sh\nother\n").unwrap();

    let result = fixture.resolve("1", &mut numbers(&["1"])).await;

    let Err(BridgeFailure::Error(error)) = result else {
        panic!("{result:?}")
    };
    assert_eq!(error.code(), "engine.pack_invalid");
    assert!(fixture.started().is_empty());
}
