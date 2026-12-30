// SPDX-License-Identifier: GPL-3.0-or-later
// Unsafe code is required to call libc::mallopt and to set a variable of the environment: both
// have no safe form, and are sound while the program has one thread.
#![allow(unsafe_code)]

//! How freely the app and the page's process take memory (docs/17-decisions.md, G101).

use moonreel_tools::users_env::PAGE_HEAP;

/// Each thread that is busy at the same time as others gets a pool of its own, and what is freed
/// in one is of no use to the others. More than two gained no time.
#[cfg(target_env = "gnu")]
const POOLS: libc::c_int = 2;
/// A block from this size on goes back to the system when it is freed. glibc begins with this
/// value and raises it with each large block, such as a picture, so that later ones are kept.
#[cfg(target_env = "gnu")]
const LARGE: libc::c_int = 128 * 1024;

/// Call it first in `main`: it is only sound while there is no other thread, and the page's
/// process inherits the environment.
pub fn hold_back() {
    #[cfg(target_env = "gnu")]
    // SAFETY: mallopt only changes parameters of the allocator, and no other thread uses it yet.
    unsafe {
        // One that is refused leaves the default.
        libc::mallopt(libc::M_ARENA_MAX, POOLS);
        libc::mallopt(libc::M_MMAP_THRESHOLD, LARGE);
    }
    let (name, value) = PAGE_HEAP;
    // Somebody who sets it by hand wants another value.
    if std::env::var_os(name).is_none() {
        // SAFETY: no other thread reads the environment yet.
        unsafe { std::env::set_var(name, value) };
    }
}
