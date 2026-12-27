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
    use moonreel_common::pack::PackOrigin;
    use moonreel_updates::testing::{ThrowawayKeys, list, pack};
    use moonreel_updates::{Change, SignedBy};
    use serde_json::json;
    use tauri::async_runtime::block_on;
    use tokio::sync::mpsc;
    use wiremock::matchers::any;
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

    use crate::commands::app::bootstrap;
    use crate::commands::engine::{packs, search};
    use crate::engine::engine_test::{Host, fake_pack, scripts};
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

        begin(state.updates().unwrap());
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
            block_on(state.close());
        }
    }
}
