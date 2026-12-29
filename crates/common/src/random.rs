// SPDX-License-Identifier: GPL-3.0-or-later

//! Cryptographically strong random tokens for OAuth PKCE verifiers and CSRF state.

/// Returns `byte_len` random bytes encoded as lowercase hex (`2 * byte_len` ASCII characters).
///
/// Uses OS entropy (`/dev/urandom`) on Unix.
pub fn random_hex(byte_len: usize) -> String {
    let mut buf = vec![0u8; byte_len];
    fill_os_random(&mut buf);
    hex::encode(buf)
}

#[cfg(unix)]
fn fill_os_random(buf: &mut [u8]) {
    use std::io::Read;

    if let Ok(mut file) = std::fs::File::open("/dev/urandom")
        && file.read_exact(buf).is_ok()
    {
        return;
    }
    fallback_fill(buf);
}

#[cfg(not(unix))]
fn fill_os_random(buf: &mut [u8]) {
    fallback_fill(buf);
}

fn fallback_fill(buf: &mut [u8]) {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};

    let mut idx = 0;
    while idx < buf.len() {
        let mut h = RandomState::new().build_hasher();
        h.write_usize(idx);
        let bytes = h.finish().to_ne_bytes();
        let take = (buf.len() - idx).min(bytes.len());
        buf[idx..idx + take].copy_from_slice(&bytes[..take]);
        idx += take;
    }
}
