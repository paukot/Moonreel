// SPDX-License-Identifier: GPL-3.0-or-later

//! The escape hatch: a script that nobody has checked.

use moonreel_updates::{Fetched, SignedBy};
use sha2::{Digest, Sha256};

use super::*;

const PLACE: &str = "/pystardust/ani-cli/master/ani-cli";

fn script(version: &str) -> Vec<u8> {
    format!("#!/bin/sh\nversion_number=\"{version}\"\n").into()
}

fn sum(script: &[u8]) -> String {
    hex::encode(Sha256::digest(script))
}

fn id(script: &[u8]) -> String {
    format!("untested-{}", &sum(script)[..12])
}

impl World {
    /// Upstream has this version now, and the user has looked for it.
    async fn found(&self, version: &str) -> Vec<u8> {
        let script = script(version);
        self.publish(PLACE, script.clone());
        assert_eq!(
            self.updates.fetch_untested().await.unwrap(),
            Fetched::Unchecked {
                version: version.into(),
                sha256: sum(&script),
                size: script.len(),
            }
        );
        script
    }

    /// The same, and the user took it, and it worked.
    async fn taken(&self, version: &str) -> Vec<u8> {
        let script = self.found(version).await;
        let tested = self.updates.accept_untested(&sum(&script)).await.unwrap();
        assert_eq!(tested.verdict, Verdict::Passed);
        assert_eq!(self.active(), id(&script));
        script
    }

    async fn accept(&self, script: &[u8]) -> Result<Tested, UpdatesError> {
        self.updates.accept_untested(&sum(script)).await
    }

    fn folders(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.packs())
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

#[tokio::test]
async fn nothing_is_written_or_run_before_the_user_has_agreed() {
    let world = World::new().await;
    let script = world.found("4.99.0").await;

    assert_eq!(world.installed().await, [BUNDLED]);
    assert!(world.tests().is_empty() && world.folders().is_empty());

    world.updates.discard_untested();
    let error = world.accept(&script).await.unwrap_err();
    assert!(matches!(error, UpdatesError::UntestedExpired), "{error}");
}

#[tokio::test]
async fn a_script_that_passes_is_used_and_replaces_the_pin() {
    let world = World::new().await;
    world.set("engine.pinned_pack", json!(BUNDLED)).await;
    let script = world.taken("4.99.0").await;

    assert_eq!(world.tests(), [id(&script)]);
    assert_eq!(world.settings.current().engine_pinned_pack, None);
    let packs = world.updates.packs().await.unwrap().packs;
    let taken = packs.iter().find(|pack| pack.id == id(&script)).unwrap();
    assert!(taken.active && taken.removable);
    assert_eq!(
        (taken.origin, taken.test, taken.ani_cli_version.as_str()),
        (PackOrigin::Untested, Some(Verdict::Passed), "4.99.0")
    );
    let written = world.packs().join(id(&script)).join("ani-cli");
    assert_eq!(std::fs::read(written).unwrap(), script);

    // Nothing replaces it by itself, also not when nothing newer is known.
    world.updates.check(Asked::Timer).await.unwrap_err();
    assert_eq!(world.active(), id(&script));
}

#[tokio::test]
async fn a_script_that_does_not_pass_changes_nothing_and_can_be_tested_again() {
    let mut world = World::new().await;
    world.set("engine.pinned_pack", json!(BUNDLED)).await;
    let script = world.found("4.99.0").await;

    for (nth, verdict) in [Verdict::Failed, Verdict::Unclear].into_iter().enumerate() {
        world.will(verdict);
        let tested = world.accept(&script).await.unwrap();
        assert_eq!((tested.verdict, world.tests().len()), (verdict, nth + 1));
        assert!(tested.stopped.is_some());
        assert_eq!(world.active(), BUNDLED);
        let pin = world.settings.current().engine_pinned_pack.clone();
        assert_eq!(pin.as_deref(), Some(BUNDLED));
        let packs = world.updates.packs().await.unwrap().packs;
        let kept = packs.iter().find(|pack| pack.id == id(&script)).unwrap();
        assert_eq!(kept.test, Some(verdict));
    }
    // It is still here after a check and a restart, for the page to tell of it.
    world.publish_list(1, &[]);
    world.updates.check(Asked::Timer).await.unwrap();
    world.restart(world.signing.keys()).await;
    assert_eq!(world.folders(), [id(&script)]);
    assert_eq!(
        world.updates.fetch_untested().await.unwrap(),
        Fetched::Installed {
            pack: id(&script),
            version: "4.99.0".into(),
            sha256: sum(&script),
            is_checked: false,
            active: false,
        }
    );
    assert_eq!(
        world.accept(&script).await.unwrap().verdict,
        Verdict::Passed
    );
    assert_eq!(world.active(), id(&script));
}

#[tokio::test]
async fn one_that_is_tested_again_is_chosen_past_what_was_released_in_between() {
    let world = World::new().await;
    let script = world.found("4.99.0").await;
    world.will(Verdict::Failed);
    world.accept(&script).await.unwrap();
    let between = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, std::slice::from_ref(&between));
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.active(), NEW);

    world.accept(&script).await.unwrap();
    world.updates.check(Asked::SourceInUse).await.unwrap();
    assert_eq!(world.active(), id(&script));

    let later = world.entry(NEWER, "2026-12-02T00:00:00Z");
    world.publish_list(2, &[between, later]);
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.active(), NEWER);
}

#[tokio::test]
async fn only_one_of_them_is_kept() {
    let world = World::new().await;
    world.taken("4.98.0").await;
    let second = world.taken("4.99.0").await;
    assert_eq!(world.installed().await, [BUNDLED, &id(&second)]);
    assert_eq!(world.folders(), [id(&second)]);
}

#[tokio::test]
async fn a_script_that_is_known_is_not_offered_unchecked() {
    let world = World::new().await;
    let script = script("2.0.0");
    let mut entry = pack(NEW, &world.server.uri(), &script, None);
    entry["ani_cli_version"] = json!("2.0.0");
    world.publish(&format!("/{NEW}/ani-cli"), script.clone());
    world.publish_list(1, &[entry]);
    world.publish(PLACE, script.clone());
    world.set("engine.auto_update", json!(false)).await;
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(
        world.updates.fetch_untested().await.unwrap(),
        Fetched::Listed {
            pack: NEW.into(),
            version: "2.0.0".into(),
        }
    );

    world.updates.install(NEW).await.unwrap();
    assert_eq!(
        world.updates.fetch_untested().await.unwrap(),
        Fetched::Installed {
            pack: NEW.into(),
            version: "2.0.0".into(),
            sha256: sum(&script),
            is_checked: true,
            active: true,
        }
    );
}

#[tokio::test]
async fn of_two_packs_with_the_script_the_one_in_use_is_named() {
    let world = World::new().await;
    let script = script("2.0.0");
    let entry = |id: &str, released_at: &str| {
        let mut entry = pack(id, &world.server.uri(), &script, None);
        entry["released_at"] = json!(released_at);
        world.publish(&format!("/{id}/ani-cli"), script.clone());
        entry
    };
    let (old, new) = (
        entry(NEW, "2026-12-01T00:00:00Z"),
        entry(NEWER, "2026-12-02T00:00:00Z"),
    );
    world.publish(PLACE, script.clone());
    world.publish_list(1, std::slice::from_ref(&old));
    world.updates.check(Asked::Click).await.unwrap();
    world.publish_list(2, &[old, new]);
    world.updates.check(Asked::Click).await.unwrap();

    for id in [NEWER, NEW] {
        world.updates.use_pack(Some(id)).await.unwrap();
        let found = world.updates.fetch_untested().await.unwrap();
        let named = matches!(&found, Fetched::Installed { pack, active: true, .. } if pack == id);
        assert!(named, "{found:?}");
    }
}

#[tokio::test]
async fn a_withdrawn_script_is_never_taken_and_is_left_when_it_is_in_use() {
    let mut world = World::new().await;
    let script = world.found("4.99.0").await;
    let withdrawn = [json!({
        "id": "4.99.0-made-up-1", "state": "revoked", "ani_cli": { "sha256": sum(&script) }
    })];
    world.publish_list(1, &withdrawn);
    world.updates.refresh_list().await.unwrap();
    for error in [
        world.accept(&script).await.unwrap_err(),
        world.updates.fetch_untested().await.unwrap_err(),
    ] {
        assert!(matches!(error, UpdatesError::UntestedWithdrawn), "{error}");
    }
    assert_eq!(world.installed().await, [BUNDLED]);

    world.publish_list(2, &[]);
    world.updates.refresh_list().await.unwrap();
    world.taken("4.99.0").await;
    world.told();
    world.publish_list(3, &withdrawn);
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.active(), BUNDLED);
    assert_eq!(world.installed().await, [BUNDLED]);
    let Ok(Change::Toast(toast)) = world.changes.try_recv() else {
        panic!("the user is told nothing");
    };
    assert_eq!(toast.code, "updates.pack_withdrawn");
    assert_eq!(
        serde_json::to_value(&toast.params).unwrap()["version"],
        "4.99.0"
    );
}

#[tokio::test]
async fn a_checked_pack_released_later_takes_over_and_an_older_one_does_not() {
    let world = World::new().await;
    let known = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, std::slice::from_ref(&known));
    world.updates.check(Asked::Click).await.unwrap();
    let script = world.taken("4.99.0").await;
    world.updates.check(Asked::Click).await.unwrap();
    assert_eq!(world.active(), id(&script));

    let newer = world.entry(NEWER, "2026-12-02T00:00:00Z");
    world.publish_list(2, &[known, newer]);
    world.updates.check(Asked::Timer).await.unwrap();
    assert_eq!(world.active(), NEWER);
    assert_eq!(world.folders(), [NEW, NEWER]);
}

#[tokio::test]
async fn removing_the_one_in_use_goes_back_without_asking_anybody() {
    let world = World::new().await;
    let script = world.taken("4.99.0").await;
    sources_of_two_providers(&world).await;
    let (asked, tests) = (world.server.received_requests().await, world.tests());

    world.updates.remove(&id(&script)).await.unwrap();
    assert_eq!(world.active(), BUNDLED);
    assert_eq!(world.installed().await, [BUNDLED]);
    assert!(world.folders().is_empty());
    assert_eq!(world.tests(), tests);
    let now = world.server.received_requests().await;
    assert_eq!(now.unwrap().len(), asked.unwrap().len());
    assert!(world.database.latest_source(SHOW).await.unwrap().is_some());
}

#[tokio::test]
async fn what_is_not_ani_cli_is_refused() {
    let world = World::new().await;
    let error = world.updates.fetch_untested().await.unwrap_err();
    assert!(
        matches!(error, UpdatesError::UntestedFetchFailed(_)),
        "{error}"
    );

    world.publish(PLACE, b"<html>busy</html>\n".into());
    let error = world.updates.fetch_untested().await.unwrap_err();
    assert!(
        matches!(error, UpdatesError::UntestedRejected(_)),
        "{error}"
    );

    let mut large = script("4.99.0");
    large.extend(vec![b'\n'; 300_000]);
    world.publish(PLACE, large);
    let error = world.updates.fetch_untested().await.unwrap_err();
    assert!(
        matches!(error, UpdatesError::UntestedFetchFailed(_)),
        "{error}"
    );
}

/// The list may name a commit of the same repository, and no other place.
#[tokio::test]
async fn the_list_can_name_another_file_of_upstream_only() {
    let world = World::new().await;
    let commit = "/pystardust/ani-cli/abc/ani-cli";
    world.publish(commit, script("4.97.0"));
    world.publish("/somebody/ani-cli/master/ani-cli", script("6.6.6"));
    world.publish(PLACE, script("4.99.0"));
    let uri = world.server.uri();
    for (sequence, place, version) in [
        (1, commit, "4.97.0"),
        (2, "/somebody/ani-cli/master/ani-cli", "4.99.0"),
    ] {
        let mut newest = list(sequence, &[]);
        newest["upstream"] = json!({ "untested_url": format!("{uri}{place}") });
        world.publish("/first", world.signing.sign(SignedBy::Current, &newest));
        world.updates.refresh_list().await.unwrap();
        let found = world.updates.fetch_untested().await.unwrap();
        assert!(matches!(found, Fetched::Unchecked { version: found, .. } if found == version));
    }
}

#[tokio::test]
async fn a_redirect_to_another_repository_is_refused() {
    let world = World::new().await;
    let elsewhere = "/somebody/ani-cli/master/ani-cli";
    world.publish(elsewhere, script("6.6.6"));
    let other = ResponseTemplate::new(302).insert_header("location", elsewhere);
    Mock::given(wiremock::matchers::path(PLACE))
        .respond_with(other)
        .with_priority(1)
        .mount(&world.server)
        .await;

    let error = world.updates.fetch_untested().await.unwrap_err();
    assert!(error.to_string().contains("redirected"), "{error}");
    assert_eq!(world.requests(elsewhere).await, 1);
}

#[tokio::test]
async fn a_folder_that_nobody_accepted_goes_at_the_start() {
    let mut world = World::new().await;
    for name in ["untested-0123456789ab", "kept"] {
        std::fs::create_dir_all(world.packs().join(name)).unwrap();
    }
    world.restart(world.signing.keys()).await;
    assert_eq!(world.folders(), ["kept"]);
}

#[tokio::test]
async fn the_page_can_see_which_pack_is_being_tested() {
    let world = World::new().await;
    let entry = world.entry(NEW, "2026-12-01T00:00:00Z");
    world.publish_list(1, &[entry]);
    let script = world.found("4.99.0").await;
    let mut changed = world.updates.packs_changed();
    let testing = async || world.updates.packs().await.unwrap().testing;

    for (nth, pack) in [NEW.to_owned(), id(&script)].into_iter().enumerate() {
        world.engine.holds.send_replace(true);
        let mut tested = world.engine.tested.subscribe();
        let test = async {
            if nth == 0 {
                world.updates.check(Asked::Click).await.unwrap();
            } else {
                world.accept(&script).await.unwrap();
            }
        };
        let look = async {
            tested.wait_for(|tested| tested.len() > nth).await.unwrap();
            assert!(changed.has_changed().unwrap());
            assert_eq!(testing().await, [pack]);
            changed.borrow_and_update();
            world.engine.holds.send_replace(false);
        };
        tokio::join!(test, look);
        assert!(changed.has_changed().unwrap());
        assert!(testing().await.is_empty());
    }
}

#[tokio::test]
async fn the_page_hears_of_a_change_and_of_a_test_it_asked_for() {
    let world = World::new().await;
    let mut changed = world.updates.packs_changed();
    changed.borrow_and_update();

    world
        .updates
        .keep_test(BUNDLED, Verdict::Unclear)
        .await
        .unwrap();
    assert!(!changed.has_changed().unwrap());
    assert!(world.updates.packs().await.unwrap().works);
    world
        .updates
        .keep_test(BUNDLED, Verdict::Failed)
        .await
        .unwrap();
    assert!(changed.has_changed().unwrap());
    assert!(!world.updates.packs().await.unwrap().works);
}
