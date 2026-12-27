// SPDX-License-Identifier: GPL-3.0-or-later
//! The updates of the app as the host puts them together. What they decide is tested in
//! `crates/updates`.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use moonreel_updates::SignedBy;
use moonreel_updates::testing::ThrowawayKeys;
use serde_json::json;

use crate::updater::Busy;
use crate::updater_key;

#[test]
fn a_restart_stops_only_what_the_user_agreed_to() {
    let busy = |downloads, plays| Busy { downloads, plays };
    let nothing = busy(0, false);
    assert!(nothing.ask().is_ok());
    for (now, code) in [(busy(2, false), [2.0, 0.0]), (busy(0, true), [0.0, 1.0])] {
        let error = serde_json::to_value(now.ask().unwrap_err()).unwrap();
        assert_eq!(error["code"], "updates.app_busy");
        let asked = json!({ "downloads": code[0], "playing": code[1] });
        assert_eq!(error["params"], asked);
    }

    // What runs now, what the user agreed to, and whether that covers it.
    for (now, agreed, is_known) in [
        (nothing, nothing, true),
        (nothing, busy(1, true), true),
        (busy(1, false), nothing, false),
        (busy(0, true), nothing, false),
        (busy(3, false), busy(1, false), true),
        (busy(1, false), busy(0, true), false),
        (busy(1, true), busy(1, false), false),
        (busy(1, true), busy(1, true), true),
    ] {
        assert_eq!(now.is_known_from(agreed), is_known, "{now:?} {agreed:?}");
    }
}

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

    /// What decides whether a file is installed, through the plugin.
    #[cfg(all(target_os = "linux", feature = "managed-downloads"))]
    mod fetching {
        use std::fs;

        use base64::Engine;
        use base64::engine::general_purpose::STANDARD;
        use moonreel_common::error::CommandError;
        use moonreel_updates::testing::ThrowawayKeys;
        use moonreel_updates::{AppInstallError, AppUpdateState, SignedBy};
        use serde_json::json;
        use tauri::async_runtime::block_on;
        use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};
        use wiremock::matchers::path;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        use super::super::key_file;
        use crate::engine::engine_test::Host;
        use crate::overrides::Overrides;
        use crate::state::AppState;
        use crate::updater::install::{fetch, plugin, take_on};

        const FILE: &[u8] = b"\x7fELF\x02\x01\x01\x00AI\x02 and the rest";

        /// Tauri without a window, with the plugin as the app has it.
        fn app() -> tauri::App<MockRuntime> {
            let mut context = mock_context(noop_assets());
            let updater = json!({ "pubkey": "" });
            context
                .config_mut()
                .plugins
                .0
                .insert("updater".into(), updater);
            mock_builder().plugin(plugin()).build(context).unwrap()
        }

        struct World {
            host: Host,
            keys: ThrowawayKeys,
            server: MockServer,
        }

        impl World {
            fn new() -> Self {
                Self {
                    host: Host::new(),
                    keys: ThrowawayKeys::default(),
                    server: block_on(MockServer::start()),
                }
            }

            fn answer(&self, name: &str, answer: ResponseTemplate) {
                block_on(
                    Mock::given(path(name))
                        .respond_with(answer)
                        .mount(&self.server),
                );
            }

            /// As `tauri signer sign` makes it, for this version or for none.
            fn signature(&self, by: SignedBy, version: Option<&str>) -> String {
                let version =
                    version.map_or(String::new(), |version| format!("\tversion:{version}"));
                let comment = format!("timestamp:1800000000\tfile:Moonreel.AppImage{version}");
                STANDARD.encode(self.keys.signature_saying(by, FILE, &comment))
            }

            /// Offers 99.0.0 with a file at this address and this signature, and gives what the
            /// app makes of it.
            fn fetch(
                &self,
                url: &str,
                signature: &str,
            ) -> Result<Option<Vec<u8>>, AppInstallError> {
                let target = format!("linux-{}", std::env::consts::ARCH);
                let list = json!({
                    "version": "99.0.0",
                    "platforms": { target: { "url": url, "signature": signature } },
                });
                self.answer("/beta.json", ResponseTemplate::new(200).set_body_json(list));
                let state = self.start();
                let service = &state.updater().unwrap().service;
                block_on(service.check(1)).unwrap();
                let mut install = service.begin_install().unwrap();
                let key = key_file(&self.keys.line(SignedBy::Current));
                let http = service.client().unwrap();
                let fetched = block_on(fetch(app().handle(), &mut install, &key, http));
                drop(install);
                block_on(state.close());
                fetched
            }

            fn start(&self) -> AppState {
                let image = self.host.path("Moonreel.AppImage");
                fs::write(&image, "the old one").unwrap();
                self.host.start(&Overrides {
                    update: Some(*self.server.address()),
                    update_key: Some("a key".into()),
                    appimage: Some(image),
                    ..self.host.overrides(None)
                })
            }

            fn file(&self) -> String {
                self.answer("/file", ResponseTemplate::new(200).set_body_bytes(FILE));
                format!("{}/file", self.server.uri())
            }
        }

        fn reason<E: Into<CommandError>>(fetched: Result<Option<Vec<u8>>, E>) -> String {
            let Err(error) = fetched else {
                panic!("nothing failed");
            };
            let error: CommandError = error.into();
            let told = serde_json::to_value(error).unwrap();
            told["params"]["reason"].as_str().unwrap().to_owned()
        }

        #[test]
        fn a_file_signed_for_its_version_is_taken() {
            let world = World::new();
            let signature = world.signature(SignedBy::Current, Some("99.0.0"));
            let fetched = world.fetch(&world.file(), &signature);
            assert_eq!(fetched.unwrap().unwrap(), FILE);
        }

        #[test]
        fn a_file_signed_by_another_key_is_refused() {
            let world = World::new();
            let signature = world.signature(SignedBy::Spare, Some("99.0.0"));
            assert_eq!(reason(world.fetch(&world.file(), &signature)), "signature");
        }

        #[test]
        fn another_file_than_the_signed_one_is_refused() {
            let world = World::new();
            world.answer(
                "/other",
                ResponseTemplate::new(200).set_body_bytes(&FILE[1..]),
            );
            let signature = world.signature(SignedBy::Current, Some("99.0.0"));
            let url = format!("{}/other", world.server.uri());
            assert_eq!(reason(world.fetch(&url, &signature)), "signature");
        }

        /// The list is not signed: whoever changes it could call an old file a new version.
        #[test]
        fn a_genuine_file_of_another_version_is_refused() {
            for version in [Some("0.0.1"), None] {
                let world = World::new();
                let signature = world.signature(SignedBy::Current, version);
                let fetched = world.fetch(&world.file(), &signature);
                assert_eq!(reason(fetched), "signature", "{version:?}");
            }
        }

        #[test]
        fn a_file_of_a_foreign_host_is_not_even_asked_for() {
            let world = World::new();
            let signature = world.signature(SignedBy::Current, Some("99.0.0"));
            let other = block_on(MockServer::start());
            for url in [
                format!("{}/file", other.uri()),
                "https://example.com/Moonreel.AppImage".into(),
                "file:///etc/passwd".into(),
            ] {
                let fetched = World::new().fetch(&url, &signature);
                assert!(
                    matches!(&fetched, Err(AppInstallError::Download(why)) if why.contains("not allowed"))
                );
                assert_eq!(reason(fetched), "download");
            }

            // Nor when an allowed one sends the app there.
            let redirect = ResponseTemplate::new(302)
                .insert_header("location", format!("{}/file", other.uri()));
            world.answer("/moved", redirect);
            let url = format!("{}/moved", world.server.uri());
            assert_eq!(reason(world.fetch(&url, &signature)), "download");
            assert!(block_on(other.received_requests()).unwrap().is_empty());
        }

        /// Not only as an answer to the click: the page has to say why, and lead to the download.
        #[test]
        fn a_program_that_may_not_be_replaced_is_told_before_anything_is_fetched() {
            let world = World::new();
            let list = json!({ "version": "99.0.0" });
            world.answer("/beta.json", ResponseTemplate::new(200).set_body_json(list));
            let state = world.start();
            let updater = state.updater().unwrap();
            let (service, image) = (&updater.service, updater.image.as_ref().unwrap());
            block_on(service.check(1)).unwrap();

            let file = world.host.path("Moonreel.AppImage");
            fs::rename(&file, world.host.path("moved")).unwrap();
            assert!(take_on(service, image).is_none());
            let AppUpdateState::Failed { error } = service.status().state else {
                panic!("{:?}", service.status());
            };
            assert_eq!(reason(Err(error)), "replaced");

            fs::rename(world.host.path("moved"), &file).unwrap();
            assert!(take_on(service, image).is_some());
            block_on(state.close());
        }

        #[test]
        fn a_file_that_does_not_come_is_no_new_version() {
            let world = World::new();
            let url = format!("{}/nothing", world.server.uri());
            let signature = world.signature(SignedBy::Current, Some("99.0.0"));
            assert_eq!(reason(world.fetch(&url, &signature)), "download");
        }
    }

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
