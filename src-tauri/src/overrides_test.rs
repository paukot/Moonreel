// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::OsString;

use super::{Overrides, read};

/// Runs only without the `e2e` feature, so `--all-features` leaves it out: CI and the checks
/// of docs/19-stack.md run the host's tests once without features.
#[cfg(not(feature = "e2e"))]
#[test]
fn a_normal_build_does_not_even_read_the_test_variables() {
    let overrides = read(|name| -> Option<OsString> { panic!("{name} was read") });

    assert_eq!(overrides, Overrides::default());
}

#[cfg(feature = "e2e")]
#[test]
fn an_e2e_build_takes_the_folders_and_the_mock_server_from_its_variables() {
    let overrides = read(|name| match name {
        "MOONREEL_E2E_DATA_DIR" => Some("/tmp/data".into()),
        "MOONREEL_E2E_ANILIST" => Some("127.0.0.1:4010".into()),
        "MOONREEL_E2E_UPDATE" => Some("127.0.0.1:4012".into()),
        "MOONREEL_E2E_UPDATE_KEY" => Some("another key".into()),
        "MOONREEL_E2E_APPIMAGE" => Some("/tmp/app".into()),
        "MOONREEL_E2E_FOLDER" => Some("/tmp/anime".into()),
        _ => None,
    });

    assert_eq!(overrides.data, Some("/tmp/data".into()));
    assert_eq!(overrides.anilist, "127.0.0.1:4010".parse().ok());
    assert_eq!(overrides.update, "127.0.0.1:4012".parse().ok());
    assert_eq!(overrides.update_key.as_deref(), Some("another key"));
    assert_eq!(overrides.appimage, Some("/tmp/app".into()));
    assert_eq!(overrides.folder, Some("/tmp/anime".into()));
}

#[cfg(feature = "e2e")]
#[test]
fn a_mock_server_is_only_ever_on_this_machine() {
    for value in ["192.0.2.1:80", "graphql.anilist.co:443", "127.0.0.1", ""] {
        let overrides = read(|_| Some(value.into()));

        assert_eq!(overrides.anilist, None, "{value:?}");
        assert_eq!(overrides.update, None, "{value:?}");
    }
}

#[cfg(feature = "e2e")]
#[test]
fn an_empty_variable_is_not_a_folder() {
    let overrides = read(|_| Some(OsString::new()));

    assert_eq!(overrides, Overrides::default());
}
