// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::pack::{BRIDGE, ModeScope, PackInfo, PackOrigin, SCRIPT, Verdict};
use tempfile::TempDir;

/// SHA-256 of "a" and "b".
const A: &str = "ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb";
const B: &str = "3e23e8160039594a33894f6564e1b1348bbd7a0088d42c4acb73eeaed59c009d";

fn info(bridge: Option<&str>) -> PackInfo {
    PackInfo {
        id: "1-made-up-1".into(),
        ani_cli_version: "1".into(),
        ani_cli_commit: None,
        ani_cli_sha256: A.into(),
        provider: "made-up".into(),
        bridge_protocol: bridge.map(|_| 1),
        bridge_sha256: bridge.map(Into::into),
        mode_scope: ModeScope::All,
        min_app_version: None,
        origin: PackOrigin::Signed,
        installed_at: String::new(),
    }
}

#[test]
fn both_files_are_checked() {
    let folder = TempDir::new().unwrap();
    let write = |name: &str, text: &str| std::fs::write(folder.path().join(name), text).unwrap();
    let check = |bridge| info(bridge).check_files(folder.path());

    assert!(check(None).unwrap_err().starts_with("ani-cli: "));
    write(SCRIPT, "a");
    assert_eq!(check(None), Ok(()));
    assert!(check(Some(B)).is_err());
    write(BRIDGE, "b");
    assert_eq!(check(Some(B)), Ok(()));
    write(BRIDGE, "c");
    assert_eq!(
        check(Some(B)),
        Err("moonreel-bridge.sh has another checksum".into())
    );
    write(SCRIPT, "A");
    assert_eq!(check(None), Err("ani-cli has another checksum".into()));
}

#[test]
fn stored_words_are_read_back() {
    for origin in [
        PackOrigin::Bundled,
        PackOrigin::Signed,
        PackOrigin::Untested,
    ] {
        assert_eq!(PackOrigin::named(origin.name()), Some(origin));
    }
    for verdict in [Verdict::Passed, Verdict::Failed, Verdict::Unclear] {
        assert_eq!(Verdict::named(verdict.name()), Some(verdict));
    }
    assert_eq!(PackOrigin::named("other"), None);
}
