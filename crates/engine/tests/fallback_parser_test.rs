// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic)]

//! The parsers of fallback mode, against what each supported ani-cli version really left
//! behind and against damaged and awkward text.

use std::fs;
use std::path::Path;

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_engine::EngineError;
use moonreel_engine::fallback_parser::{
    Captured, HistoryLine, captured, is_episode, last_played, links, user_agent,
};

/// The recorded files whose name holds `part`, of every version.
fn recorded(part: &str) -> Vec<(String, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/fixtures/outputs");
    let mut found = Vec::new();
    for version in fs::read_dir(folder).unwrap() {
        for file in fs::read_dir(version.unwrap().path()).unwrap() {
            let path = file.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if name.starts_with("fallback-") && name.contains(part) {
                found.push((name, fs::read_to_string(path).unwrap()));
            }
        }
    }
    assert!(!found.is_empty(), "{part}");
    found.sort();
    found
}

fn is_refused<T: std::fmt::Debug>(result: &Result<T, EngineError>) -> bool {
    matches!(result, Err(EngineError::ParseFailed { .. }))
}

fn noise() -> String {
    "upstream says something\n".repeat(2 * 1024 * 1024 / 24)
}

#[test]
fn reads_every_recorded_menu() {
    let mut lists = Vec::new();
    for (name, text) in recorded("-capture") {
        let list = captured(&text).unwrap();
        assert_eq!(captured(&text.replace('\n', "\r\n")).as_ref(), Ok(&list));
        lists.push(match list {
            Captured::Shows(shows) => {
                let places: Vec<_> = shows.iter().map(|(number, _)| *number).collect();
                assert!(places.iter().copied().eq(1..=shows.len() as u32), "{name}");
                assert_eq!(shows[0].1, "ONE PIECE");
                assert_eq!(shows[1].1, "One Piece Film: Red");
                (name, "shows", shows.len())
            }
            Captured::Episodes(episodes) => {
                assert_eq!(episodes[0].0, "1");
                (name, "episodes", episodes.len())
            }
        });
    }
    insta::assert_debug_snapshot!(lists);
}

#[test]
fn reads_every_recorded_link_list() {
    for (name, text) in recorded("-debug-links") {
        let found = links(&text).unwrap().unwrap();
        let lines = text
            .lines()
            .skip_while(|line| *line != "All links:")
            .skip(1);
        let count = lines.take_while(|line| *line != "Selected link:").count();
        assert_eq!(found.len(), count, "{name}");
        for link in &found {
            assert!(link.url.starts_with("https://example.invalid/"), "{name}");
            assert!(
                link.quality.ends_with('p') || link.quality == "default",
                "{link:?}"
            );
            assert!(!link.server.is_empty(), "{link:?}");
        }
        let windows = text.replace('\n', "\r\n");
        assert_eq!(links(&windows).unwrap().as_ref(), Some(&found), "{name}");
        let noisy = noise() + &text + &noise();
        assert_eq!(links(&noisy).unwrap(), Some(found), "{name}");

        let (cut, _) = text.split_once("Selected link:").unwrap();
        assert!(is_refused(&links(cut)), "{name}");
        assert!(is_refused(&links(&cut[..cut.len() / 2])), "{name}");
    }
}

#[test]
fn a_run_that_stopped_at_a_menu_has_no_links() {
    for (_, text) in recorded("-single-stdout") {
        assert_eq!(links(&text), Ok(None));
    }
}

#[test]
fn reads_every_recorded_history() {
    for (name, text) in recorded("-history") {
        let expected = HistoryLine {
            episode: EpisodeNumber("1".into()),
            anilist_id: Some(AnilistId(21)),
            title: "ONE PIECE".into(),
        };
        let windows = text.replace('\n', "\r\n");
        assert_eq!(last_played(&text).as_ref(), Some(&expected), "{name}");
        assert_eq!(last_played(&windows), Some(expected), "{name}");
    }
}

#[test]
fn a_menu_keeps_awkward_titles_whole() {
    let text = "PROMPT\tSelect anime: \n1 a\t\"b\" 'c' | > 2\n2 2 Broke\n3 \n";
    let shows = [(1, "a \"b\" 'c' | > 2"), (2, "2 Broke"), (3, "")];
    let shows = shows.map(|(number, title)| (number, title.to_owned()));
    assert_eq!(captured(text), Ok(Captured::Shows(shows.into())));
}

#[test]
fn a_menu_that_makes_no_sense_is_refused() {
    for text in [
        "",
        "Select anime: \n1 A\n",
        "PROMPT\tSelect quality: \n1080p\n",
        "PROMPT\tSelect anime: \nA\n",
        "PROMPT\tSelect anime: \n0 A\n",
        "PROMPT\tSelect episode: \n1\ntwo\n",
    ] {
        assert!(is_refused(&captured(text)), "{text:?}");
    }
}

#[test]
fn a_link_is_split_from_the_right() {
    let list = |line: &str| format!("noise\nAll links:\n{line}\nSelected link:\nx\n");
    let one = |line: &str| links(&list(line)).unwrap().unwrap().remove(0);

    let link = one("1080p Two Words >https://example.invalid/a|b>c.m3u8|r|o|1|a|s");
    assert_eq!((&*link.quality, &*link.server), ("1080p", "Two Words"));
    assert_eq!(link.url, "https://example.invalid/a|b>c.m3u8");
    assert_eq!(link.referer.as_deref(), Some("r"));
    assert_eq!(link.origin.as_deref(), Some("o"));
    assert_eq!(link.audio_url.as_deref(), Some("a"));
    assert_eq!(link.subtitle_url.as_deref(), Some("s"));
    assert!(link.hls);

    let link = one("default A >https://example.invalid/a.mp4|||0||");
    assert_eq!(
        (link.hls, link.referer, link.subtitle_url),
        (false, None, None)
    );

    for line in [
        "",
        "no address",
        "1080p A >x|1",
        "1080p A >x|||yes||",
        "1080p A >|||1||",
    ] {
        assert!(is_refused(&links(&list(line))), "{line:?}");
    }
}

#[test]
fn a_history_line_may_lack_the_id() {
    let line = last_played("9\tal:9\tOlder\n2.5\tother:1\tA\tB\n\n").unwrap();
    assert_eq!(line.episode.0, "2.5");
    assert_eq!(line.anilist_id, None);
    assert_eq!(line.title, "A B");
    for text in ["", "\n", "1", "1\tal:1", "x\tal:1\tA"] {
        assert_eq!(last_played(text), None, "{text:?}");
    }
}

#[test]
fn an_episode_is_a_plain_number() {
    for number in ["1", "0", "2.5", "1100"] {
        assert!(is_episode(number), "{number}");
    }
    for other in ["", "-1", "1-3", "1 3", ".5", "a", "1\n2", "１"] {
        assert!(!is_episode(other), "{other:?}");
    }
}

#[test]
fn reads_the_user_agent_of_a_script() {
    let script = "a=1\nagent=\"Made/1.0 (up)\"\nagent=\"later\"\n";
    assert_eq!(user_agent(script).as_deref(), Some("Made/1.0 (up)"));
    for script in ["", "agent=\"$other\"\n", "agent=\"\"\n", "agent=\"cut"] {
        assert_eq!(user_agent(script), None, "{script:?}");
    }
}
