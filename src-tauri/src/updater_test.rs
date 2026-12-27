// SPDX-License-Identifier: GPL-3.0-or-later
//! The updates of the app as the host puts them together. What they decide is tested in
//! `crates/updates`.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use moonreel_updates::SignedBy;
use moonreel_updates::testing::ThrowawayKeys;
use serde_json::json;

use crate::updater_key;

/// As `tauri signer generate` writes it.
fn key_file(line: &str) -> String {
    STANDARD.encode(format!("untrusted comment: a key of a test\n{line}\n"))
}

#[test]
fn a_published_build_needs_a_key_and_any_other_may_go_without() {
    let read = |key: serde_json::Value, publish| {
        let configuration = json!({ "plugins": { "updater": { "pubkey": key } } });
        updater_key::key(&configuration.to_string(), publish)
    };
    let real = key_file(&ThrowawayKeys::default().line(SignedBy::Current));

    assert_eq!(read(json!(""), false), Ok(String::new()));
    assert!(read(json!(""), true).unwrap_err().contains("needs the key"));
    for publish in [false, true] {
        assert_eq!(read(json!(real), publish), Ok(real.clone()));
        for wrong in ["PLACEHOLDER".into(), key_file("RWnothing"), "%%".into()] {
            assert!(read(json!(wrong), publish).is_err(), "{wrong}");
        }
        assert!(read(json!(null), publish).is_err());
    }
    assert!(updater_key::key("{}", false).is_err());
}

/// The file of this tree, which the build has read already.
#[test]
fn the_configuration_has_a_place_for_the_key() {
    let configuration = include_str!("../tauri.conf.json");
    assert!(updater_key::key(configuration, false).is_ok());
}

/// Only an `e2e` build asks a server of the test.
#[cfg(feature = "e2e")]
mod e2e {
    use moonreel_updates::AppUpdateState;
    use serde_json::json;
    use tauri::async_runtime::block_on;
    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use crate::commands::app::bootstrap;
    use crate::engine::engine_test::Host;
    use crate::overrides::Overrides;

    #[test]
    fn a_newer_version_is_there_for_a_page_that_comes_later() {
        let host = Host::new();
        let server = block_on(MockServer::start());
        let list = ResponseTemplate::new(200).set_body_json(json!({ "version": "99.0.0" }));
        block_on(
            Mock::given(path("/beta.json"))
                .respond_with(list)
                .mount(&server),
        );
        let state = host.start(&Overrides {
            update: Some(*server.address()),
            update_key: Some("a key".into()),
            ..host.overrides(None)
        });

        block_on(state.updater().unwrap().service.check(1)).unwrap();
        let page = serde_json::to_value(bootstrap(&state)).unwrap();
        assert_eq!(page["app_update"]["offer"]["version"], "99.0.0");
        block_on(state.close());
    }

    #[test]
    fn without_a_server_and_a_key_nobody_is_asked() {
        let host = Host::new();
        let server = block_on(MockServer::start());
        for overrides in [
            host.overrides(None),
            Overrides {
                update: Some(*server.address()),
                ..host.overrides(None)
            },
        ] {
            let state = host.start(&overrides);
            let status = block_on(state.updater().unwrap().service.check(1)).unwrap();
            assert_eq!(status.state, AppUpdateState::Off);
            block_on(state.close());
        }
        assert!(block_on(server.received_requests()).unwrap().is_empty());
    }
}
