// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_player::PlayerError;
use moonreel_storage::settings::Backend;

/// Code, its parameters in order of name, and whether its action is Retry.
type Row = (String, Vec<String>, bool);

#[test]
fn every_variant_is_a_row_of_the_catalogue() {
    let text = include_str!("../../../docs/10-errors-and-recovery.md");
    let catalogue: Vec<Row> = text
        .lines()
        .filter(|line| line.starts_with("| `player."))
        .map(|line| line.split('|').map(str::trim).collect::<Vec<_>>())
        .map(|cells| {
            let name = |cell: &str| cell.trim_matches('`').to_owned();
            let mut params: Vec<_> = cells[2]
                .split(", ")
                .map(name)
                .filter(|param| !param.is_empty())
                .collect();
            params.sort();
            (name(cells[1]), params, cells[4].starts_with("Retry"))
        })
        .collect();

    let detail = || "text".to_owned();
    let all = [
        PlayerError::NoBackend { detail: detail() },
        PlayerError::BackendStartFailed {
            backend: Backend::Mpv,
            detail: detail(),
        },
        PlayerError::LoadFailed { detail: detail() },
        PlayerError::StreamFailed { detail: detail() },
        PlayerError::FileMissing,
        PlayerError::FileFailed { detail: detail() },
        PlayerError::IpcLost,
    ];
    for error in all.map(CommandError::from) {
        // Why nothing started, what would install a missing player and which one is used
        // instead, only the session knows: it adds them.
        let added: &[&str] = match error.code.as_str() {
            "player.no_backend" => &["reason", "command", "family"],
            "player.backend_start_failed" => &["used"],
            _ => &[],
        };
        let error = added
            .iter()
            .fold(error, |error, param| error.with_param(param, "text"));
        let mut params: Vec<_> = error.params.into_keys().collect();
        params.sort();
        let row = (error.code, params, error.retryable);
        assert!(catalogue.contains(&row), "{row:?} is not in {catalogue:?}");
    }
}
