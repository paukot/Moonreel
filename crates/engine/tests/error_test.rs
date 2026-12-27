// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::time::Duration;

use moonreel_common::error::{CommandError, ErrorParam};
use moonreel_common::ids::Mode;
use moonreel_engine::EngineError;

fn all() -> Vec<EngineError> {
    let detail = || "text".to_owned();
    vec![
        EngineError::NoPack,
        EngineError::PackInvalid {
            pack: "1".into(),
            reason: detail(),
        },
        EngineError::PackRevoked { pack: "1".into() },
        EngineError::RuntimeMissing { detail: detail() },
        EngineError::DependencyMissing {
            program: "curl".into(),
        },
        EngineError::CloudflareBlocked { detail: detail() },
        EngineError::Network { detail: detail() },
        EngineError::HttpStatus {
            status: "503".into(),
            detail: detail(),
        },
        EngineError::Timeout {
            after: Duration::from_secs(20),
        },
        EngineError::NoEpisodes,
        EngineError::NoSources { mode: Mode::Dub },
        EngineError::NoValidSources,
        EngineError::EpisodeNotReleased,
        EngineError::InvalidEpisode,
        EngineError::ResultShifted,
        EngineError::ParseFailed { detail: detail() },
        EngineError::UpstreamFailed { detail: detail() },
        EngineError::Internal { detail: detail() },
    ]
}

/// Code, whether it has a parameter, and whether its action is Retry.
type Row = (String, Option<String>, bool);

fn catalogue() -> Vec<Row> {
    let text = include_str!("../../../docs/10-errors-and-recovery.md");
    text.lines()
        .filter(|line| line.starts_with("| `engine."))
        .map(|line| line.split('|').map(str::trim).collect::<Vec<_>>())
        // The table of the diagnostics bundle has fewer columns.
        .filter(|cells| cells.len() == 6)
        .map(|cells| {
            let name = |cell: &str| cell.trim_matches('`').to_owned();
            let param = Some(name(cells[2])).filter(|param| !param.is_empty());
            (name(cells[1]), param, cells[4].contains("Retry"))
        })
        .collect()
}

#[test]
fn every_variant_is_a_row_of_the_catalogue() {
    let rows: Vec<Row> = all()
        .into_iter()
        .map(CommandError::from)
        .map(|error| {
            assert!(error.params.len() < 2);
            let param = error.params.keys().next().cloned();
            (error.code, param, error.retryable)
        })
        .collect();
    assert_eq!(rows, catalogue());
}

#[test]
fn parameters_carry_their_values() {
    let params = |error: EngineError| CommandError::from(error).params;
    let one = |name: &str, value: &str| {
        BTreeMap::from([(name.to_owned(), ErrorParam::Text(value.into()))])
    };
    assert_eq!(
        params(EngineError::NoSources { mode: Mode::Dub }),
        one("mode", "dub")
    );
    let after = Duration::from_secs(45);
    assert_eq!(params(EngineError::Timeout { after }), one("seconds", "45"));
}

#[test]
fn a_search_is_taken_out_of_what_the_script_said() {
    let said = EngineError::UpstreamFailed {
        detail: "exit 1: no page for one+piece".into(),
    };
    assert_eq!(
        said.without_query("one piece"),
        EngineError::UpstreamFailed {
            detail: "exit 1: no page for <query>".into(),
        }
    );
}
