// SPDX-License-Identifier: GPL-3.0-or-later

//! Compiles in which keys may sign the engine manifest and the lowest number it may have
//! (docs/12-updates.md, Keys).

use std::path::Path;

#[path = "src/key_file.rs"]
mod key_file;

fn main() -> Result<(), String> {
    println!("cargo::rerun-if-env-changed=MOONREEL_PUBLISH");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../engine/manifest");
    let read = |name: &str| {
        let file = folder.join(name);
        println!("cargo::rerun-if-changed={}", file.display());
        std::fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))
    };

    let publish = std::env::var("MOONREEL_PUBLISH").is_ok_and(|value| value == "1");
    let keys = key_file::keys(
        &read("keys/current.pub")?,
        &read("keys/spare.pub")?,
        publish,
    )?;
    println!("cargo::rustc-env=MOONREEL_MANIFEST_KEY={}", keys.current);
    println!(
        "cargo::rustc-env=MOONREEL_MANIFEST_SPARE_KEY={}",
        keys.spare
    );

    let lowest = read("min-sequence")?;
    let lowest: u64 = lowest
        .trim()
        .parse()
        .map_err(|error| format!("engine/manifest/min-sequence: {error}"))?;
    println!("cargo::rustc-env=MOONREEL_MANIFEST_MIN_SEQUENCE={lowest}");
    Ok(())
}
