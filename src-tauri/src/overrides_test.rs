// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::OsString;

use super::{Overrides, read};

/// Runs only without the `e2e` feature, so `--all-features` leaves it out: CI and the checks
/// of docs/19-stack.md run the host's tests once without features.
#[cfg(not(feature = "e2e"))]
#[test]
fn a_normal_build_does_not_even_read_the_test_variables() {
    let overrides = read(|name| -> Option<OsString> {
        assert!(
            cfg!(debug_assertions) && name == "MOONREEL_FORCE_FALLBACK",
            "{name} was read"
        );
        None
    });

    assert_eq!(overrides, Overrides::default());
}

#[cfg(any(debug_assertions, feature = "e2e"))]
#[test]
fn fallback_mode_is_forced_by_a_one_and_nothing_else() {
    for (value, forced) in [("1", true), ("0", false), ("", false), ("true", false)] {
        let overrides = read(|name| (name == "MOONREEL_FORCE_FALLBACK").then(|| value.into()));

        assert_eq!(overrides.force_fallback, forced, "{value:?}");
    }
}

#[cfg(feature = "e2e")]
#[test]
fn an_e2e_build_takes_the_folders_and_the_mock_server_from_its_variables() {
    let overrides = read(|name| match name {
        "MOONREEL_E2E_DATA_DIR" => Some("/tmp/data".into()),
        "MOONREEL_E2E_PACK" => Some("/tmp/pack".into()),
        "MOONREEL_E2E_ANILIST" => Some("127.0.0.1:4010".into()),
        "MOONREEL_E2E_MANIFEST" => Some("127.0.0.1:4011".into()),
        "MOONREEL_E2E_MANIFEST_KEY" => Some("a key".into()),
        "MOONREEL_E2E_UPDATE" => Some("127.0.0.1:4012".into()),
        "MOONREEL_E2E_UPDATE_KEY" => Some("another key".into()),
        "MOONREEL_E2E_APPIMAGE" => Some("/tmp/app".into()),
        "MOONREEL_E2E_SEARCH_PATH" => Some("/tmp/bin".into()),
        _ => None,
    });

    assert_eq!(overrides.data, Some("/tmp/data".into()));
    assert_eq!(overrides.pack, Some("/tmp/pack".into()));
    assert_eq!(overrides.anilist, "127.0.0.1:4010".parse().ok());
    assert_eq!(overrides.manifest, "127.0.0.1:4011".parse().ok());
    assert_eq!(overrides.manifest_key.as_deref(), Some("a key"));
    assert_eq!(overrides.update, "127.0.0.1:4012".parse().ok());
    assert_eq!(overrides.update_key.as_deref(), Some("another key"));
    assert_eq!(overrides.appimage, Some("/tmp/app".into()));
    assert_eq!(overrides.search_path, Some("/tmp/bin".into()));
}

#[cfg(feature = "e2e")]
#[test]
fn a_mock_server_is_only_ever_on_this_machine() {
    for value in ["192.0.2.1:80", "graphql.anilist.co:443", "127.0.0.1", ""] {
        let overrides = read(|_| Some(value.into()));

        assert_eq!(overrides.anilist, None, "{value:?}");
        assert_eq!(overrides.manifest, None, "{value:?}");
        assert_eq!(overrides.update, None, "{value:?}");
    }
}

#[cfg(feature = "e2e")]
#[test]
fn an_empty_variable_is_not_a_folder() {
    let overrides = read(|_| Some(OsString::new()));

    assert_eq!(overrides, Overrides::default());
}
