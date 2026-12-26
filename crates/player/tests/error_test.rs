// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_player::PlayerError;
use moonreel_storage::settings::Backend;

/// Code, its parameter, and whether its action is Retry.
type Row = (String, String, bool);

#[test]
fn every_variant_is_a_row_of_the_catalogue() {
    let text = include_str!("../../../docs/10-errors-and-recovery.md");
    let catalogue: Vec<Row> = text
        .lines()
        .filter(|line| line.starts_with("| `player."))
        .map(|line| line.split('|').map(str::trim).collect::<Vec<_>>())
        .map(|cells| {
            let name = |cell: &str| cell.trim_matches('`').to_owned();
            (
                name(cells[1]),
                name(cells[2]),
                cells[4].starts_with("Retry"),
            )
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
        PlayerError::IpcLost,
    ];
    for error in all.map(CommandError::from) {
        let params: Vec<_> = error.params.into_keys().collect();
        let row = (error.code, params.join(" "), error.retryable);
        assert!(catalogue.contains(&row), "{row:?} is not in {catalogue:?}");
    }
}
