// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic)]

//! Fallback mode with the real menu stand-ins and a made-up ani-cli, under every shell of
//! docs/15-testing.md, Engine fixtures. Nothing here uses the network.

use std::fs;
use std::sync::Arc;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, SourceRefKind};
use moonreel_engine::bridge::BridgeFailure;
use moonreel_engine::fallback::{Fallback, Found, Place};
use moonreel_engine::launcher::{Launcher, Shell};
use moonreel_engine::limits::Limits;
use moonreel_engine::pack::{ListedPack, Pack, Trust};
use moonreel_engine::runner::ProcessRunner;
use moonreel_engine::{EngineError, Resolved, shims};
use serde_json::json;
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

use support::{engine_folder, environment, shells};

mod support;

struct Fixture {
    shell: Shell,
    pack: TempDir,
    scratch: TempDir,
    trust: Trust,
}

impl Fixture {
    fn new(shell: Shell) -> Self {
        let pack = TempDir::new().unwrap();
        let script = engine_folder().join("fixtures/fake-ani-cli/fallback/ani-cli");
        let script = fs::read(script).unwrap();
        fs::write(pack.path().join("ani-cli"), &script).unwrap();
        let sha256 = hex::encode(Sha256::digest(&script));
        let description = json!({
            "id": "made-up", "ani_cli_version": "5.2.4", "ani_cli_sha256": sha256,
            "provider": "made-up", "origin": "signed", "installed_at": "2026-12-26T00:00:00Z"
        });
        fs::write(pack.path().join("pack.json"), description.to_string()).unwrap();
        Self {
            shell,
            pack,
            scratch: TempDir::new().unwrap(),
            trust: Trust {
                packs: vec![ListedPack {
                    id: "made-up".into(),
                    ani_cli_sha256: sha256,
                    bridge_sha256: None,
                    selftest_title: String::new(),
                }],
                accepted: Vec::new(),
            },
        }
    }

    /// Each with limits of its own, so that no test waits for the pause between two starts.
    async fn fallback(&self) -> Fallback {
        Fallback {
            launcher: Launcher {
                runner: Arc::new(ProcessRunner::default()),
                limits: Arc::new(Limits::default()),
                shell: self.shell.clone(),
                env: environment(&self.shell, &self.scratch),
                trust: self.trust.clone(),
                typed: true,
            },
            pack: Pack::load(self.pack.path().to_owned()).await.unwrap(),
        }
    }

    async fn search(&self, query: &str) -> Result<Found, EngineError> {
        let fallback = self.fallback().await;
        let found = fallback
            .search(query, Mode::Sub, &CancellationToken::new())
            .await;
        self.assert_clean();
        found
    }

    async fn episodes(&self, query: &str, index: u32) -> Result<Vec<String>, EngineError> {
        let place = Place {
            query,
            index,
            title: "",
            id: None,
        };
        let fallback = self.fallback().await;
        let episodes = fallback
            .episodes(place, Mode::Sub, &CancellationToken::new())
            .await;
        self.assert_clean();
        let episodes = episodes.map_err(EngineError::from);
        episodes.map(|list| list.into_iter().map(|number| number.0).collect())
    }

    async fn resolve(
        &self,
        (index, title): (u32, &str),
        episode: &str,
        mode: Mode,
    ) -> Result<Resolved, EngineError> {
        let place = Place {
            query: "big show",
            index,
            title,
            id: None,
        };
        let episode = EpisodeNumber(episode.into());
        self.fallback()
            .await
            .resolve(place, &episode, mode, &CancellationToken::new())
            .await
            .map_err(EngineError::from)
    }

    /// Nothing of a run stays behind, and nothing got past the quoting.
    fn assert_clean(&self) {
        assert_eq!(fs::read_dir(self.scratch.path()).unwrap().count(), 0);
    }
}

fn titles(found: &Found) -> Vec<&str> {
    found.shows.iter().map(|show| &*show.title).collect()
}

fn numbers(list: &[&str]) -> Vec<EpisodeNumber> {
    list.iter()
        .map(|number| EpisodeNumber((*number).into()))
        .collect()
}

#[tokio::test]
async fn a_search_lists_the_shows_with_their_places() {
    for shell in shells() {
        let found = Fixture::new(shell).search("big show").await.unwrap();

        assert_eq!(
            titles(&found),
            ["Big Show", "Big Show: \"The Movie\"", "Éclair — 夜"]
        );
        assert_eq!(found.episodes, None);
        assert_eq!(found.shows[1].anilist_id, None);
        assert_eq!(
            found.shows[1].source_ref.kind,
            SourceRefKind::Fallback {
                query: "big show".into(),
                index: 2,
                title: "Big Show: \"The Movie\"".into()
            }
        );
    }
}

#[tokio::test]
async fn a_query_is_one_argument_and_never_an_option() {
    for shell in shells() {
        let fixture = Fixture::new(shell);
        let awkward = r#"a'b"c $(touch x) `touch y` ; * \n %s -U"#;
        assert_eq!(titles(&fixture.search(awkward).await.unwrap())[0], awkward);
        let found = fixture.search(" --U d ").await.unwrap();
        assert_eq!(titles(&found)[0], "U d");
    }
}

#[tokio::test]
async fn a_single_result_goes_on_to_its_episodes() {
    for shell in shells() {
        let fixture = Fixture::new(shell);

        // The script does not say what it found.
        let found = fixture.search("single").await.unwrap();
        assert_eq!(titles(&found), ["single"]);
        assert_eq!(found.episodes, Some(numbers(&["1", "2", "2.5", "3"])));
        let SourceRefKind::Fallback { index, title, .. } = &found.shows[0].source_ref.kind else {
            panic!()
        };
        assert_eq!((*index, &**title), (1, ""));

        let found = fixture.search("solo").await.unwrap();
        assert_eq!(titles(&found), ["The Only Film"]);
        assert_eq!(found.shows[0].anilist_id, Some(AnilistId(32)));
        assert_eq!(found.episodes, Some(numbers(&["1"])));

        let found = fixture.search("unreleased").await.unwrap();
        assert_eq!(titles(&found), ["unreleased"]);
        assert_eq!(found.episodes, Some(vec![]));
    }
}

#[tokio::test]
async fn a_search_without_results_is_no_error() {
    for shell in shells() {
        let fixture = Fixture::new(shell);
        assert_eq!(fixture.search("nothing").await, Ok(Found::default()));
        assert_eq!(fixture.search(" -- ").await, Ok(Found::default()));
        let error = fixture.search("blocked").await.unwrap_err();
        assert_eq!(error.code(), "engine.cloudflare_blocked");
    }
}

#[tokio::test]
async fn lists_the_episodes_of_a_place() {
    for shell in shells() {
        let fixture = Fixture::new(shell);
        let list = fixture.episodes("big show", 1).await.unwrap();
        assert_eq!(list, ["1", "2", "2.5", "3"]);
        assert_eq!(fixture.episodes("solo", 1).await.unwrap(), ["1"]);
        assert_eq!(
            fixture.episodes("unreleased", 1).await,
            Err(EngineError::NoEpisodes)
        );
        for query in ["big show", "nothing"] {
            assert_eq!(
                fixture.episodes(query, 99).await,
                Err(EngineError::ResultShifted),
                "{query}"
            );
        }
    }
}

#[tokio::test]
async fn resolves_an_episode_and_says_which_show_it_was() {
    for shell in shells() {
        let fixture = Fixture::new(shell);

        let resolved = fixture.resolve((1, "Big Show"), "2.5", Mode::Dub).await;

        let resolved = resolved.unwrap();
        assert_eq!(resolved.anilist_id, Some(AnilistId(21)));
        assert_eq!(resolved.title.as_deref(), Some("Big Show"));
        assert_eq!(resolved.links.len(), 3);
        let best = &resolved.links[0];
        assert_eq!((&*best.quality, &*best.server), ("1080p", "Beta Two"));
        assert_eq!(best.url, "https://example.invalid/21/dub/2.5/b|c>d.m3u8");
        fixture.assert_clean();
    }
}

#[tokio::test]
async fn a_resolve_that_fails_says_why() {
    for shell in shells() {
        let fixture = Fixture::new(shell);
        let movie = (2, "Big Show: \"The Movie\"");
        for (place, episode, mode, expected) in [
            ((2, "Big Show"), "1", Mode::Sub, EngineError::ResultShifted),
            (
                movie,
                "1",
                Mode::Dub,
                EngineError::NoSources { mode: Mode::Dub },
            ),
            (movie, "77", Mode::Sub, EngineError::InvalidEpisode),
            // The script would take each of these for something else than one episode.
            (movie, "-1", Mode::Sub, EngineError::InvalidEpisode),
            (movie, "1-3", Mode::Sub, EngineError::InvalidEpisode),
            (movie, "1 2", Mode::Sub, EngineError::InvalidEpisode),
            (movie, "", Mode::Sub, EngineError::InvalidEpisode),
        ] {
            let result = fixture.resolve(place, episode, mode).await;
            assert_eq!(result, Err(expected), "{place:?} {episode:?}");
        }
    }
}

#[tokio::test]
async fn two_resolves_at_once_do_not_mix_their_files() {
    for shell in shells() {
        let fixture = Fixture::new(shell);
        let (one, other) = tokio::join!(
            fixture.resolve((1, "Big Show"), "1", Mode::Sub),
            fixture.resolve((3, "Éclair — 夜"), "2", Mode::Sub),
        );
        assert_eq!(one.unwrap().anilist_id, Some(AnilistId(21)));
        assert_eq!(other.unwrap().anilist_id, Some(AnilistId(23)));
        fixture.assert_clean();
    }
}

#[cfg(unix)]
#[tokio::test]
async fn the_users_menus_lose_against_the_stand_ins() {
    use std::os::unix::fs::PermissionsExt;

    for shell in shells() {
        let fixture = Fixture::new(shell);
        let users = TempDir::new().unwrap();
        for name in ["rofi", "dmenu"] {
            let menu = users.path().join(name);
            fs::write(&menu, "#!/bin/sh\nhead -n 1\n").unwrap();
            fs::set_permissions(&menu, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut fallback = fixture.fallback().await;
        let env = &mut fallback.launcher.env;
        let old = env.inherited["PATH"].clone();
        let folders = std::iter::once(users.path().to_owned()).chain(std::env::split_paths(&old));
        let path = std::env::join_paths(folders).unwrap();
        env.inherited.insert("PATH".into(), path);

        let found = fallback
            .search("big show", Mode::Sub, &CancellationToken::new())
            .await
            .unwrap();

        assert_eq!(found.shows.len(), 3);
    }
}

#[test]
fn both_stand_ins_are_the_same_file() {
    let read = |name: &str| fs::read(engine_folder().join("shims").join(name)).unwrap();
    assert_eq!(read("rofi"), read("dmenu"));

    let folder = TempDir::new().unwrap();
    let shims = folder.path().join("menu");
    shims::write(&shims).unwrap();
    assert_eq!(fs::read(shims.join("rofi")).unwrap(), read("rofi"));
    assert_eq!(fs::read_dir(&shims).unwrap().count(), 2);
}

#[tokio::test]
async fn a_single_episode_of_another_show_is_a_shifted_result() {
    for shell in shells() {
        let fixture = Fixture::new(shell);
        let fallback = fixture.fallback().await;
        let place = Place {
            query: "solo",
            index: 1,
            title: "A Long Series",
            id: None,
        };
        let result = fallback
            .episodes(place, Mode::Sub, &CancellationToken::new())
            .await;
        let film = BridgeFailure::AnotherShow {
            anilist_id: Some(AnilistId(32)),
            title: "The Only Film".into(),
        };
        assert_eq!(result, Err(film.clone()));

        // Two shows can have one title.
        let place = Place {
            title: "The Only Film",
            id: Some(AnilistId(9)),
            ..place
        };
        let fallback = fixture.fallback().await;
        let result = fallback
            .episodes(place, Mode::Sub, &CancellationToken::new())
            .await;
        assert_eq!(result, Err(film));
    }
}

#[tokio::test]
async fn a_film_with_only_a_dub_can_be_opened_in_dub() {
    for shell in shells() {
        let fixture = Fixture::new(shell);
        let place = Place {
            query: "dub only",
            index: 1,
            title: "The Dubbed Film",
            id: None,
        };
        let cancel = CancellationToken::new();
        let sub = fixture.fallback().await;
        assert_eq!(
            sub.episodes(place, Mode::Sub, &cancel).await,
            Err(EngineError::NoSources { mode: Mode::Sub }.into())
        );
        let dub = fixture.fallback().await;
        assert_eq!(
            dub.episodes(place, Mode::Dub, &cancel).await,
            Ok(numbers(&["1"]))
        );
    }
}

#[tokio::test]
async fn a_message_does_not_spoil_a_run_that_succeeded() {
    for shell in shells() {
        let fixture = Fixture::new(shell);
        let found = fixture.search("noisy").await.unwrap();
        assert_eq!(titles(&found), ["The Noisy Film"]);
        let place = Place {
            query: "noisy",
            index: 1,
            title: "The Noisy Film",
            id: None,
        };
        let resolved = fixture
            .fallback()
            .await
            .resolve(
                place,
                &EpisodeNumber("1".into()),
                Mode::Sub,
                &CancellationToken::new(),
            )
            .await;
        assert_eq!(resolved.unwrap().links.len(), 3);
    }
}

/// Reading a folder fails, as writing to a full disk does.
#[cfg(unix)]
#[test]
fn a_menu_that_was_not_recorded_whole_leaves_no_capture() {
    let folder = TempDir::new().unwrap();
    let capture = folder.path().join("capture");
    for shell in shells() {
        let ended = std::process::Command::new(&shell.program)
            .args(&shell.args)
            .arg(engine_folder().join("shims/rofi"))
            .args(["-dmenu", "-p", "Select anime: "])
            .env("MOONREEL_CAPTURE", &capture)
            .stdin(fs::File::open(folder.path()).unwrap())
            .output()
            .unwrap();
        assert_eq!(ended.status.code(), Some(1));
        assert!(!capture.exists(), "{:?}", shell.program);
    }
}
