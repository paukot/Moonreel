// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use super::script::{UPSTREAM, is_below, version_of};

#[test]
fn only_files_of_upstreams_repository_are_taken() {
    for good in [
        "https://raw.githubusercontent.com/pystardust/ani-cli/master/ani-cli",
        "https://raw.githubusercontent.com:443/pystardust/ani-cli/master/ani-cli",
        "https://raw.githubusercontent.com/pystardust/ani-cli/a/../master/ani-cli",
    ] {
        assert!(is_below(UPSTREAM, good), "{good}");
    }
    for bad in [
        "",
        "master/ani-cli",
        "http://raw.githubusercontent.com/pystardust/ani-cli/x",
        "https://raw.githubusercontent.com:8443/pystardust/ani-cli/x",
        "https://user@raw.githubusercontent.com/pystardust/ani-cli/x",
        "https://raw.githubusercontent.com.example.invalid/pystardust/ani-cli/x",
        "https://raw.githubusercontent.com/pystardust/ani-cli-fork/x",
        "https://raw.githubusercontent.com/someone/ani-cli/x",
        "https://raw.githubusercontent.com/pystardust/ani-cli/../../someone/x/y",
        "https://raw.githubusercontent.com/pystardust/ani-cli/%2e%2e/%2e%2e/someone/x",
        "https://raw.githubusercontent.com/pystardust/ani-cli/..%2f..%2fsomeone/x",
        "https://raw.githubusercontent.com/pystardust/ani-cli/ani-cli?x=1",
        "https://raw.githubusercontent.com/pystardust/ani-cli/ani-cli#x",
    ] {
        assert!(!is_below(UPSTREAM, bad), "{bad}");
    }
}

#[test]
fn a_script_says_its_version() {
    for (line, version) in [
        ("version_number=\"5.2.4\"", "5.2.4"),
        ("version_number=\"5\"", "5"),
        (
            "# version_number=\"1\"\nold_version_number=\"2\"\nversion_number=\"5.10\"",
            "5.10",
        ),
    ] {
        let script = format!("#!/bin/sh\n\n{line}\nmain\n");
        assert_eq!(version_of(script.as_bytes()), Ok(version));
    }
    for script in [
        include_str!("../../../engine/fixtures/fake-ani-cli/ok/ani-cli"),
        include_str!("../../../engine/fixtures/fake-ani-cli/e2e/ani-cli"),
    ] {
        assert_eq!(version_of(script.as_bytes()), Ok("5.2.4"));
    }
}

#[test]
fn anything_else_is_not_taken_for_it() {
    let version = "version_number=\"5.2.4\"\n";
    for start in [
        "",
        "\n#!/bin/sh\n",
        " #!/bin/sh\n",
        "\u{feff}#!/bin/sh\n",
        "#!/bin/bash\n",
        "#!/usr/bin/env sh\n",
        "#!/bin/shx\n",
        "#!/bin/sh -e\n",
        "#!/bin/sh\r\n",
        "<!DOCTYPE html>\n",
        "#!/bin/sh\n\0\n",
        // Two of them, equal or not: which one counts is a guess.
        "#!/bin/sh\nversion_number=\"5.2.4\"\n",
        "#!/bin/sh\nversion_number=\"5.2.5\"\n",
    ] {
        let script = format!("{start}{version}");
        assert!(version_of(script.as_bytes()).is_err(), "{start:?}");
    }
    for line in [
        "",
        "version_number='5.2.4'",
        "version_number=5.2.4",
        "version_number=\"\"",
        "version_number=\".5\"",
        "version_number=\"5.\"",
        "version_number=\"5..2\"",
        "version_number=\"v5.2\"",
        "version_number=\"5.2-rc1\"",
        "version_number=\"5,2\"",
        "version_number=\" 5.2\"",
        "version_number=\"1.2.3.4.5.6.7\"",
        "version_number=\"1234567890\"",
        "version_number=\"$(id)\"",
        "version_number=\"5.2.4\"; id",
        "version_number=\"5.2.4\" # comment",
        "  version_number=\"5.2.4\"",
        "version_number=\"5.2.4\"\r",
    ] {
        let script = format!("#!/bin/sh\n{line}\n");
        assert!(version_of(script.as_bytes()).is_err(), "{line:?}");
    }
    assert!(version_of(b"#!/bin/sh\nversion_number=\"5.2.4\"\n# \xff\n").is_err());
    let cut = b"#!/bin/sh\nversion_number=\"5.2.4\"\nma";
    assert_eq!(version_of(cut), Err("it was cut short"));
    // It has no version, like an ani-cli that says it in another way.
    let other = include_str!("../../../engine/fixtures/fake-ani-cli/fallback/ani-cli");
    assert!(version_of(other.as_bytes()).is_err());
}
