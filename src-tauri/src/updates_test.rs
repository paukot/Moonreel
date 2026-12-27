// SPDX-License-Identifier: GPL-3.0-or-later
//! The engine updates as the host puts them together. What they decide is tested in
//! `crates/updates`.

use moonreel_engine::pack::Bundled;
use moonreel_updates::{Change, read_time};
use tokio::sync::{mpsc, watch};

#[test]
fn the_pack_of_this_build_says_when_it_was_released() {
    let bundled = Bundled::read().unwrap();

    assert!(read_time(&bundled.released_at).unwrap() > 0);
}

#[test]
fn an_offer_names_the_pack_that_the_page_can_ask_for() {
    let offer = super::UpdateAvailable::Engine {
        pack: "2.0-made-up-1".into(),
        version: "2.0".into(),
    };

    assert_eq!(
        serde_json::to_value(offer).unwrap(),
        serde_json::json!({ "kind": "engine", "pack": "2.0-made-up-1", "version": "2.0" })
    );
}

/// The first check can be over before the page is there, and each thing is told once.
#[tokio::test]
async fn what_is_told_before_the_page_listens_is_kept_for_it() {
    let (tell, changes) = mpsc::unbounded_channel();
    let (send, mut heard) = mpsc::unbounded_channel();
    let page = watch::Sender::new(false);
    let to_the_page = move |change| send.send(change).unwrap();
    let handing_on = tokio::spawn(super::hand_on(changes, page.subscribe(), to_the_page));
    let messages = || Change::Messages(Vec::new());

    // The second time it is a page that is loaded again.
    for _ in 0..2 {
        page.send_replace(false);
        tell.send(messages()).unwrap();
        // All on one thread: by then the other task waits for the page.
        for _ in 0..9 {
            tokio::task::yield_now().await;
        }
        assert!(heard.try_recv().is_err());
        page.send_replace(true);
        assert_eq!(heard.recv().await, Some(messages()));
    }

    drop(tell);
    handing_on.await.unwrap();
}

/// Only an `e2e` build trusts a key made in a test.
#[cfg(feature = "e2e")]
mod e2e {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use moonreel_common::pack::{PackOrigin, Verdict};
    use moonreel_engine::LimitedBy;
    use moonreel_updates::testing::{ThrowawayKeys, list, pack};
    use moonreel_updates::{Asked, Change, Fetched, SignedBy};
    use serde_json::{Value, json};
    use tauri::async_runtime::block_on;
    use tokio::sync::mpsc;
    use wiremock::matchers::any;
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

    use crate::commands::app::bootstrap;
    use crate::commands::engine::{
        accept_untested, check_updates, fetch_untested, packs, search, use_pack,
    };
    use crate::commands::{settings, setup};
    use crate::engine::engine_test::{Host, fake_pack, fake_pack_of, scripts};
    use crate::overrides::Overrides;
    use crate::updates::begin;

    const NEW: &str = "9.9.9-e2e-1";

    /// Gives the signed list and the files of its one pack, and tells what was asked for.
    struct Files {
        signed: Vec<u8>,
        script: String,
        bridge: String,
        asked: mpsc::UnboundedSender<String>,
    }

    impl Respond for Files {
        fn respond(&self, request: &Request) -> ResponseTemplate {
            let path = request.url.path();
            let body = match path {
                "/engine-manifest.signed" => self.signed.clone(),
                _ if path.ends_with("/ani-cli") => self.script.clone().into(),
                _ => self.bridge.clone().into(),
            };
            let _ = self.asked.send(path.into());
            ResponseTemplate::new(200).set_body_bytes(body)
        }
    }

    /// The whole way of a new pack: from the list to the one that answers the user. It is
    /// signed, installed by one crate, and read and run by another.
    #[cfg(unix)]
    #[test]
    fn a_new_pack_is_fetched_when_allowed_and_used_once_the_source_answers() {
        let host = Host::new();
        let keys = ThrowawayKeys::default();
        let server = block_on(MockServer::start());
        let (script, bridge) = scripts("e2e");
        let script = format!("{script}\n# newer\n");
        let mut entry = pack(
            NEW,
            &server.uri(),
            script.as_bytes(),
            Some(bridge.as_bytes()),
        );
        entry["released_at"] = "2027-01-01T00:00:00Z".into();
        let mut newest = list(1, &[entry]);
        newest["messages"] = json!([{ "id": "1", "level": "info", "text": { "en": "Hello." } }]);
        let (asked, mut requests) = mpsc::unbounded_channel();
        let files = Files {
            signed: keys.sign(SignedBy::Current, &newest),
            script,
            bridge,
            asked,
        };
        block_on(Mock::given(any()).respond_with(files).mount(&server));
        let bundled = fake_pack(&host.path("fake"), |_| {});
        let (state, told) = host.start_telling(&Overrides {
            manifest: Some(*server.address()),
            manifest_key: Some(keys.line(SignedBy::Current)),
            ..host.overrides(Some(bundled))
        });
        let mut changes = told.unwrap().updates;
        let store = state.settings_store().unwrap();
        block_on(store.set_from_page("engine.auto_update", &json!(false))).unwrap();

        block_on(setup::accept_notice(&state)).unwrap();
        begin(state.updates().unwrap(), state.notice_accepted());
        let messages = block_on(changes.recv()).unwrap();
        assert!(matches!(messages, Change::Messages(told) if told.len() == 1));
        let offer = block_on(changes.recv()).unwrap();
        assert!(matches!(offer, Change::Available(offer) if offer.pack == NEW));
        assert_eq!(requests.try_recv().unwrap(), "/engine-manifest.signed");
        assert!(
            requests.try_recv().is_err(),
            "nothing else before it is allowed"
        );
        let answer = serde_json::to_value(bootstrap(&state)).unwrap();
        assert_eq!(answer["messages"][0]["text"]["en"], "Hello.");

        block_on(store.set_from_page("engine.auto_update", &json!(true))).unwrap();
        block_on(state.apply_settings());
        assert!(
            requests.try_recv().is_err(),
            "nothing is downloaded before the setup is finished"
        );
        assert!(
            state.engine_status().last_use.is_none(),
            "the source is not asked"
        );

        block_on(setup::finish(&state, false)).unwrap();
        let file = block_on(requests.recv()).unwrap();
        assert_eq!(file, format!("/{NEW}/ani-cli"));

        let opts = serde_json::from_value(json!({ "mode": "sub", "exact": false })).unwrap();
        block_on(search(&state, "one piece", opts)).unwrap();
        let toast = block_on(changes.recv()).unwrap();
        assert!(matches!(toast, Change::Toast(toast) if toast.code == "updates.engine_updated"));

        assert_eq!(state.engine_status().pack.as_deref(), Some(NEW));
        let packs = block_on(packs(&state)).unwrap().packs;
        let new = packs.iter().find(|pack| pack.id == NEW).unwrap();
        assert!(new.active && new.origin == PackOrigin::Signed);
        block_on(state.close());
    }

    /// What the server has at each path now.
    #[derive(Clone, Default)]
    struct Shelf(Arc<Mutex<HashMap<String, Vec<u8>>>>);

    impl Shelf {
        fn put(&self, place: &str, bytes: impl Into<Vec<u8>>) {
            self.0.lock().unwrap().insert(place.into(), bytes.into());
        }
    }

    impl Respond for Shelf {
        fn respond(&self, request: &Request) -> ResponseTemplate {
            match self.0.lock().unwrap().get(request.url.path()) {
                Some(bytes) => ResponseTemplate::new(200).set_body_bytes(bytes.clone()),
                None => ResponseTemplate::new(404),
            }
        }
    }

    /// The day the source changes, from the first failure to the signed pack that ends it: with
    /// real processes, made-up scripts and a server on this machine.
    #[cfg(unix)]
    #[test]
    fn an_engine_that_broke_is_replaced_by_the_newest_script_and_then_by_a_checked_pack() {
        let host = Host::new();
        let keys = ThrowawayKeys::default();
        let server = block_on(MockServer::start());
        let shelf = Shelf::default();
        block_on(
            Mock::given(any())
                .respond_with(shelf.clone())
                .mount(&server),
        );
        let publish = |sequence, packs: &[Value]| {
            let signed = keys.sign(SignedBy::Current, &list(sequence, packs));
            shelf.put("/engine-manifest.signed", signed);
        };
        publish(1, &[]);
        let broken = fake_pack_of("no-marker", &host.path("fake"), |_| {});
        let (state, told) = host.start_telling(&Overrides {
            manifest: Some(*server.address()),
            manifest_key: Some(keys.line(SignedBy::Current)),
            ..host.overrides(Some(broken))
        });
        block_on(setup::finish(&state, false)).unwrap();
        let mut changes = told.unwrap().updates;
        let first = state.engine_status().pack;
        let find = |query: &str| {
            let opts = serde_json::from_value(json!({ "mode": "sub", "exact": false })).unwrap();
            block_on(search(&state, query, opts))
        };
        let banner = || serde_json::to_value(bootstrap(&state)).unwrap()["banner"].clone();

        for query in ["one", "two", "one"] {
            assert_eq!(banner(), Value::Null);
            find(query).unwrap_err();
        }
        assert_eq!(banner()["code"], "engine.source_changed");
        let looked = block_on(check_updates(&state)).unwrap();
        assert!(looked.checked_recently && looked.available.is_none() && !looked.works);

        // The server has none until now.
        let error = block_on(fetch_untested(&state)).unwrap_err();
        assert_eq!(error.code, "updates.untested_fetch_failed");
        let (script, _) = scripts("fallback");
        let script = script.replacen('\n', "\nversion_number=\"5.2.4\"\n", 1);
        shelf.put("/pystardust/ani-cli/master/ani-cli", script);
        let Fetched::Unchecked { sha256, .. } = block_on(fetch_untested(&state)).unwrap() else {
            panic!("it is not known");
        };
        let error = block_on(accept_untested(&state, &"0".repeat(64))).unwrap_err();
        assert_eq!(error.code, "updates.untested_expired");
        assert_eq!(state.engine_status().pack, first);

        let result = block_on(accept_untested(&state, &sha256)).unwrap();
        assert_eq!(result.verdict, Verdict::Passed);
        let status = state.engine_status();
        assert_eq!(status.origin, Some(PackOrigin::Untested));
        assert_eq!(status.limited_by, Some(LimitedBy::NoBridge));
        assert_eq!(banner(), Value::Null);
        find("one piece").unwrap();
        let untested = status.pack.unwrap();

        // Called the same version, and released later than what there was.
        let (script, bridge) = scripts("e2e");
        shelf.put(&format!("/{NEW}/ani-cli"), script.clone());
        shelf.put(&format!("/{NEW}/moonreel-bridge.sh"), bridge.clone());
        let (script, bridge) = (script.as_bytes(), bridge.as_bytes());
        let mut checked = pack(NEW, &server.uri(), script, Some(bridge));
        checked["released_at"] = "2027-01-01T00:00:00Z".into();
        checked["ani_cli_version"] = "5.2.4".into();
        publish(2, std::slice::from_ref(&checked));
        let after = block_on(check_updates(&state)).unwrap().packs;
        assert!(after.iter().all(|pack| pack.id != untested));
        assert_eq!(state.engine_status().pack.as_deref(), Some(NEW));
        find("one piece").unwrap();

        checked["state"] = "revoked".into();
        publish(3, &[checked]);
        block_on(check_updates(&state)).unwrap();
        assert_eq!(state.engine_status().pack, first);

        let mut codes = Vec::new();
        while let Ok(change) = changes.try_recv() {
            if let Change::Toast(toast) = change {
                codes.push(toast.code);
            }
        }
        assert_eq!(codes, ["updates.engine_updated", "updates.pack_withdrawn"]);
        block_on(state.close());
    }

    /// Three failures of two shows would call the engine broken, and then a pack that failed its
    /// test takes over.
    #[cfg(unix)]
    #[test]
    fn a_source_that_is_down_does_not_cost_the_engine_that_works() {
        let host = Host::new();
        let keys = ThrowawayKeys::default();
        let server = block_on(MockServer::start());
        let shelf = Shelf::default();
        block_on(
            Mock::given(any())
                .respond_with(shelf.clone())
                .mount(&server),
        );
        let (script, bridge) = scripts("no-marker");
        shelf.put(&format!("/{NEW}/ani-cli"), script.clone());
        shelf.put(&format!("/{NEW}/moonreel-bridge.sh"), bridge.clone());
        let (script, bridge) = (script.as_bytes(), bridge.as_bytes());
        let mut broken = pack(NEW, &server.uri(), script, Some(bridge));
        broken["released_at"] = "2027-01-01T00:00:00Z".into();
        let signed = keys.sign(SignedBy::Current, &list(1, &[broken]));
        shelf.put("/engine-manifest.signed", signed);
        let works = fake_pack_of("fallback", &host.path("fake"), |_| {});
        let (state, _told) = host.start_telling(&Overrides {
            manifest: Some(*server.address()),
            manifest_key: Some(keys.line(SignedBy::Current)),
            ..host.overrides(Some(works))
        });
        block_on(setup::finish(&state, false)).unwrap();
        let first = state.engine_status().pack;
        block_on(check_updates(&state)).unwrap();
        let known = block_on(packs(&state)).unwrap().packs;
        let new = known.iter().find(|pack| pack.id == NEW).unwrap();
        assert_eq!((new.test, new.active), (Some(Verdict::Failed), false));

        for query in ["unavailable", "unavailable too", "unavailable"] {
            let opts = serde_json::from_value(json!({ "mode": "sub", "exact": false })).unwrap();
            let error = block_on(search(&state, query, opts)).unwrap_err();
            assert_eq!(error.code, "engine.http_status");
        }
        let answer = serde_json::to_value(bootstrap(&state)).unwrap();
        assert_eq!(answer["banner"], Value::Null);
        block_on(state.updates().unwrap().check(Asked::Banner)).unwrap();
        assert_eq!(state.engine_status().pack, first);
        block_on(state.close());
    }

    /// The same files, but the script of the pack is kept waiting for a word of the test.
    struct Held {
        files: Files,
        until: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
    }

    impl Respond for Held {
        fn respond(&self, request: &Request) -> ResponseTemplate {
            let answer = self.files.respond(request);
            if request.url.path().ends_with("/ani-cli")
                && let Some(until) = self.until.lock().unwrap().take()
            {
                until.recv().unwrap();
            }
            answer
        }
    }

    /// A "Use" that is still downloading while all settings are reset writes its pin after the
    /// reset. The reset is the later word, so no pin is left.
    fn a_reset_while_a_pack_is_put_to_use(pinned_before: Option<&str>) {
        let host = Host::new();
        let keys = ThrowawayKeys::default();
        let server = block_on(MockServer::start());
        let (script, bridge) = scripts("e2e");
        let script = format!("{script}\n# newer\n");
        let entry = pack(
            NEW,
            &server.uri(),
            script.as_bytes(),
            Some(bridge.as_bytes()),
        );
        let (asked, mut requests) = mpsc::unbounded_channel();
        let (go, until) = std::sync::mpsc::channel();
        let files = Files {
            signed: keys.sign(SignedBy::Current, &list(1, &[entry])),
            script,
            bridge,
            asked,
        };
        let held = Held {
            files,
            until: Mutex::new(Some(until)),
        };
        block_on(Mock::given(any()).respond_with(held).mount(&server));
        let bundled = fake_pack(&host.path("fake"), |_| {});
        let state = host.start(&Overrides {
            manifest: Some(*server.address()),
            manifest_key: Some(keys.line(SignedBy::Current)),
            ..host.overrides(Some(bundled))
        });
        let store = state.settings_store().unwrap();
        if let Some(pin) = pinned_before {
            block_on(store.set("engine.pinned_pack", &json!(pin))).unwrap();
            block_on(state.apply_settings());
        }
        block_on(setup::accept_notice(&state)).unwrap();
        block_on(state.updates().unwrap().refresh_list()).unwrap();
        assert_eq!(requests.blocking_recv().unwrap(), "/engine-manifest.signed");

        std::thread::scope(|scope| {
            let change = scope.spawn(|| block_on(use_pack(&state, Some(NEW))));
            let file = requests.blocking_recv().unwrap();
            assert_eq!(file, format!("/{NEW}/ani-cli"));
            block_on(settings::reset(&state, None)).unwrap();
            go.send(()).unwrap();
            change.join().unwrap().unwrap();
        });
        // The look that follows once the pin is gone.
        while requests.blocking_recv().unwrap() != "/engine-manifest.signed" {}
        assert_eq!(store.current().engine_pinned_pack, None);
        block_on(state.close());
    }

    #[cfg(unix)]
    #[test]
    fn a_reset_takes_the_pin_of_a_change_under_way_with_the_pin_it_found() {
        a_reset_while_a_pack_is_put_to_use(Some("5.2.4-e2e-1"));
    }

    #[cfg(unix)]
    #[test]
    fn a_reset_takes_the_pin_of_a_change_under_way_when_none_was_set() {
        a_reset_while_a_pack_is_put_to_use(None);
    }

    #[test]
    fn a_test_build_asks_nobody_without_a_server_and_a_key_of_the_test() {
        let host = Host::new();
        let bundled = fake_pack(&host.path("fake"), |_| {});
        for change in [
            Overrides::default(),
            Overrides {
                manifest: "127.0.0.1:9".parse().ok(),
                ..Overrides::default()
            },
        ] {
            let state = host.start(&Overrides {
                manifest: change.manifest,
                ..host.overrides(Some(bundled.clone()))
            });
            let error = block_on(state.updates().unwrap().refresh_list()).unwrap_err();
            assert!(
                error.to_string().contains("this build trusts none"),
                "{error}"
            );
            let error = block_on(fetch_untested(&state)).unwrap_err();
            assert_eq!(error.code, "updates.untested_fetch_failed");
            block_on(state.close());
        }
    }
}
