// SPDX-License-Identifier: GPL-3.0-or-later

//! Names from a signed list that become names on disk. The signature says who wrote them, not
//! that they are harmless. The rules are those of the strictest file system: the folder may lie
//! on an exFAT or NTFS drive or a network share.

/// Windows opens a device for these, whatever extension follows.
const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];
const NUMBERED_DEVICES: [&str; 2] = ["com", "lpt"];

/// Whether it can name a folder on every system: `[a-z0-9][a-z0-9._-]{0,63}`, without `..`, a
/// dot at the end or the name of a device.
pub fn is_folder_name(name: &str) -> bool {
    let allowed = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-');
    (1..=64).contains(&name.len())
        && name.bytes().all(allowed)
        && !name.starts_with(['.', '_', '-'])
        && !name.contains("..")
        && !name.ends_with('.')
        && !is_device(name)
}

/// Whether it stays inside the folder it is joined to, on every system.
pub fn is_inner_path(path: &str) -> bool {
    path.split('/').all(|part| {
        !part.is_empty()
            && !part.contains(|letter: char| letter.is_control() || "\\:*?\"<>|".contains(letter))
            // Also rules out `.` and `..`. Windows drops both at the end of a name.
            && !part.ends_with(['.', ' '])
            && !is_device(part)
    })
}

fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end().to_ascii_lowercase();
    let numbered = |device: &str| {
        stem.strip_prefix(device)
            .is_some_and(|number| matches!(number.as_bytes(), [b'1'..=b'9']))
    };
    DEVICES.contains(&stem.as_str()) || NUMBERED_DEVICES.iter().any(|device| numbered(device))
}
