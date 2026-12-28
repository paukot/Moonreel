// SPDX-License-Identifier: GPL-3.0-or-later

//! Engine manifests are retired; emit empty manifest key env vars for legacy crate code.

fn main() {
    println!("cargo::rustc-env=MOONREEL_MANIFEST_KEY=");
    println!("cargo::rustc-env=MOONREEL_MANIFEST_SPARE_KEY=");
    println!("cargo::rustc-env=MOONREEL_MANIFEST_MIN_SEQUENCE=0");
}
