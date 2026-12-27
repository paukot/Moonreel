// SPDX-License-Identifier: GPL-3.0-or-later

//! What a script has to look like before the user is asked whether to run it unchecked, and
//! where it may come from (docs/12-updates.md, The escape hatch). This finds accidents, such as
//! an error page. It cannot find a script that does harm.

use url::Url;

/// Upstream's repository, the only place such a script may come from.
pub const UPSTREAM: &str = "https://raw.githubusercontent.com/pystardust/ani-cli/";

const FIRST_LINE: &str = "#!/bin/sh";
const VERSION: &str = "version_number=";

/// Whether `url` is a file below `base`, also once `..` in it is worked out. The hosts a client
/// may reach are not enough: other repositories are on the same one.
pub(crate) fn is_below(base: &str, url: &str) -> bool {
    Url::parse(url).is_ok_and(|url| {
        url.as_str().starts_with(base)
            && url.query().is_none()
            && url.fragment().is_none()
            // Whoever answers may read an encoded `/` or `.` as one.
            && !url.path().contains('%')
    })
}

/// The version the script says it is, or why it is not taken for ani-cli. The version is
/// upstream's word and good for showing only.
pub(crate) fn version_of(script: &[u8]) -> Result<&str, &'static str> {
    let text = std::str::from_utf8(script).map_err(|_| "not UTF-8")?;
    if text.contains('\0') {
        return Err("it has a NUL byte");
    }
    if !text.ends_with('\n') {
        return Err("it was cut short");
    }
    let mut lines = text.split('\n');
    if lines.next() != Some(FIRST_LINE) {
        return Err("not a script for sh");
    }
    let mut versions = lines.filter_map(|line| line.strip_prefix(VERSION));
    let (Some(version), None) = (versions.next(), versions.next()) else {
        return Err("not exactly one version");
    };
    version
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .filter(|version| is_version(version))
        .ok_or("a version that is not digits and dots")
}

fn is_version(text: &str) -> bool {
    let is_number = |part: &str| {
        (1..=9).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    text.split('.').count() <= 6 && text.split('.').all(is_number)
}
