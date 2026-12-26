// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic)]

//! The real bridge against made-up ani-cli scripts, under every shell of
//! docs/15-testing.md, Engine fixtures. Nothing here uses the network.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use moonreel_common::ids::{EpisodeNumber, Mode};
use moonreel_engine::EngineError;
use moonreel_engine::bridge::{Bridge, BridgeFailure, OUTPUT_LIMIT, Shell};
use moonreel_engine::env::EngineEnv;
use moonreel_engine::limits::Limits;
use moonreel_engine::pack::{Pack, TrustedPack};
use moonreel_engine::runner::ProcessRunner;
use moonreel_tools::process::{Arg, Process, run};
use serde_json::json;
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

/// With this variable set, a shell that is not installed fails the test.
const REQUIRE_SHELLS: &str = "MOONREEL_REQUIRE_SHELLS";

const SHELLS: &[(&str, &[&str])] = if cfg!(windows) {
    &[(r"C:\Program Files\Git\usr\bin\sh.exe", &[])]
} else if cfg!(target_os = "macos") {
    &[("/bin/sh", &[])]
} else {
    &[("dash", &[]), ("bash", &["--posix"]), ("busybox", &["sh"])]
};

fn shells() -> Vec<Shell> {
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

fn engine_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine")
}

fn fake(scenario: &str) -> PathBuf {
    engine_folder().join(format!("fixtures/fake-ani-cli/{scenario}/ani-cli"))
}

fn real_bridge() -> PathBuf {
    engine_folder().join("bridges/miruro-1/moonreel-bridge.sh")
}

fn environment(shell: &Shell, scratch: &TempDir) -> EngineEnv {
    let path = std::env::var_os("PATH").unwrap();
    EngineEnv {
        inherited: BTreeMap::from([("PATH".to_owned(), path)]),
        home: scratch.path().to_owned(),
        scratch: scratch.path().to_owned(),
        // Git for Windows keeps the other programs beside its shell, but not on PATH.
        runtime: cfg!(windows).then(|| shell.program.parent().unwrap().to_owned()),
        ..EngineEnv::default()
    }
}

/// Each case runs in a scratch folder of its own, which has to stay empty.
async fn answer(shell: &Shell, script: PathBuf, args: &[&str]) -> String {
    let scratch = TempDir::new().unwrap();
    let mut all_args: Vec<_> = shell.args.iter().map(Arg::plain).collect();
    all_args.extend([Arg::plain(real_bridge()), Arg::plain(script)]);
    all_args.extend(args.iter().map(Arg::plain));
    let process = Process {
        program: shell.program.clone(),
        args: all_args,
        env: environment(shell, &scratch).build(None).unwrap(),
        folder: scratch.path().to_owned(),
        timeout: Duration::from_secs(20),
        output_limit: OUTPUT_LIMIT,
    };
    let output = run(process, &CancellationToken::new()).await.unwrap();
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);

    let mut text = format!("exit {}\n", output.code.unwrap());
    for (stream, bytes) in [("out", output.stdout), ("err", output.stderr)] {
        for line in String::from_utf8(bytes).unwrap().split_inclusive('\n') {
            writeln!(text, "{stream} {line:?}").unwrap();
        }
    }
    text
}

#[tokio::test]
async fn every_shell_gives_the_same_answers() {
    const SHOW: &str = "21:s1:21";
    let cases: &[(&str, &str, &[&str])] = &[
        ("selftest", "ok", &["selftest"]),
        ("search", "ok", &["search", "big show", "sub"]),
        (
            "search_awkward",
            "ok",
            &["search", r#"a'b"c $(touch x) `touch y` ; * \n %s"#, "sub"],
        ),
        ("episodes", "ok", &["episodes", SHOW, "sub"]),
        ("episodes_none", "ok", &["episodes", "0:none:", "sub"]),
        ("links_sub", "ok", &["links", SHOW, "2.5", "sub"]),
        ("links_dub", "ok", &["links", SHOW, "1", "dub"]),
        ("links_too_few_arguments", "ok", &["links", SHOW, "1"]),
        ("unknown_operation", "ok", &["download"]),
        ("no_operation", "ok", &[]),
        ("no_script", "does-not-exist", &["selftest"]),
        ("no_results", "no-results", &["search", "x", "sub"]),
        ("blocked_search", "cloudflare", &["search", "x", "sub"]),
        ("blocked_episodes", "cloudflare", &["episodes", SHOW, "sub"]),
        ("blocked_links", "cloudflare", &["links", SHOW, "1", "sub"]),
        ("renamed_function", "renamed-function", &["selftest"]),
        ("no_marker", "no-marker", &["selftest"]),
        ("missing_curl", "missing-curl", &["selftest"]),
        ("dub_missing", "dub-missing", &["links", SHOW, "1", "dub"]),
        (
            "dub_missing_sub",
            "dub-missing",
            &["links", SHOW, "1", "sub"],
        ),
    ];
    for shell in shells() {
        for (name, scenario, args) in cases {
            insta::assert_snapshot!(*name, answer(&shell, fake(scenario), args).await);
        }
    }
}

struct Fixture {
    scratch: TempDir,
    _pack: TempDir,
    bridge: Bridge,
}

impl Fixture {
    /// A pack of the real bridge and a made-up script, run by real processes.
    async fn new(shell: Shell, scenario: &str) -> Self {
        let folder = TempDir::new().unwrap();
        let copy = |from: PathBuf, name: &str| {
            let bytes = fs::read(from).unwrap();
            fs::write(folder.path().join(name), &bytes).unwrap();
            hex::encode(Sha256::digest(&bytes))
        };
        let script = copy(fake(scenario), "ani-cli");
        let bridge = copy(real_bridge(), "moonreel-bridge.sh");
        let description = json!({
            "id": "made-up", "ani_cli_version": "5.2.4", "ani_cli_sha256": script,
            "provider": "made-up", "bridge_protocol": 1, "bridge_sha256": bridge,
            "mode_scope": "links", "origin": "signed", "installed_at": "2026-12-26T00:00:00Z"
        });
        fs::write(folder.path().join("pack.json"), description.to_string()).unwrap();
        let scratch = TempDir::new().unwrap();
        let bridge = Bridge {
            runner: Arc::new(ProcessRunner),
            limits: Arc::new(Limits::default()),
            env: environment(&shell, &scratch),
            shell,
            pack: Pack::load(folder.path().to_owned()).await.unwrap(),
            trusted: vec![TrustedPack {
                id: "made-up".into(),
                ani_cli_sha256: script,
                bridge_sha256: Some(bridge),
            }],
        };
        Self {
            scratch,
            _pack: folder,
            bridge,
        }
    }
}

#[tokio::test]
async fn an_episode_is_found_and_resolved() {
    for shell in shells() {
        let Fixture {
            bridge,
            scratch: _scratch,
            _pack,
        } = Fixture::new(shell, "ok").await;
        let cancel = CancellationToken::new();

        let shows = bridge.search("big show", Mode::Sub, &cancel).await.unwrap();
        assert_eq!(shows.len(), 3);
        assert_eq!(shows[1].title, "Big Show: \"The Movie\"  (2nd cut)");
        assert_eq!(shows[1].mal_id, None);
        assert_eq!(shows[2].title, "Éclair — 夜");

        let episode = EpisodeNumber("2.5".into());
        let mut known = Vec::new();
        let resolved = bridge
            .resolve("21:s1:21", &episode, Mode::Dub, &mut known, &cancel)
            .await
            .unwrap();
        assert_eq!(known.len(), 4);
        assert_eq!(resolved.links.len(), 4);
        let two_words = &resolved.links[1];
        assert_eq!(two_words.server, "Beta Two");
        assert_eq!(two_words.url, "https://example.invalid/dub/2.5/b|c>d.m3u8");
    }
}

#[tokio::test]
async fn too_much_output_is_refused() {
    for shell in shells() {
        let fixture = Fixture::new(shell, "huge-output").await;
        let cancel = CancellationToken::new();
        let result = fixture.bridge.search("x", Mode::Sub, &cancel).await;
        assert!(
            matches!(
                result,
                Err(BridgeFailure::Error(EngineError::ParseFailed { .. }))
            ),
            "{result:?}"
        );
    }
}

/// The script and the process it starts hold a named pipe open, so its end proves that both
/// are dead.
#[cfg(unix)]
#[tokio::test]
async fn a_timeout_kills_the_script_and_what_it_started() {
    use std::io::{BufRead, BufReader, Read};

    for shell in shells() {
        let Fixture {
            bridge,
            scratch,
            _pack,
        } = Fixture::new(shell, "slow").await;
        let alive = scratch.path().join("alive");
        let made = std::process::Command::new("mkfifo")
            .arg(&alive)
            .status()
            .unwrap();
        assert!(made.success());

        let running = tokio::spawn(async move {
            let cancel = CancellationToken::new();
            bridge.search("x", Mode::Sub, &cancel).await
        });
        let mut pipe = tokio::task::spawn_blocking(move || {
            let mut pipe = BufReader::new(fs::File::open(alive).unwrap());
            let mut line = String::new();
            pipe.read_line(&mut line).unwrap();
            assert_eq!(line, "started\n");
            pipe
        })
        .await
        .unwrap();

        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(20)).await;
        let result = running.await.unwrap();
        tokio::time::resume();
        assert!(
            matches!(
                result,
                Err(BridgeFailure::Error(EngineError::Timeout { .. }))
            ),
            "{result:?}"
        );

        let (done, ended) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            let mut rest = Vec::new();
            let _ = done.send(pipe.read_to_end(&mut rest).is_ok());
        });
        let ended = tokio::time::timeout(Duration::from_secs(10), ended).await;
        assert_eq!(ended, Ok(Ok(true)), "a process survived");
    }
}
