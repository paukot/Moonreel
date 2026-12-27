#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Builds the AppImage, the .deb and the .rpm of a commit in the build image and checks them
# (docs/11-platforms-and-packaging.md, Linux packages). Needs Podman, without root, and git and
# curl. Nothing is installed, and everything it writes is in the work folder, but for the image.
#
#   packaging/build-linux.sh <work folder> [<commit>]    the packages are left in <work folder>/out
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
work=${1:?usage: build-linux.sh <work folder> [<commit>]}
commit=$(git -C "$repo" rev-parse --verify "${2:-HEAD}^{commit}")
mkdir -p "$work"
work=$(cd "$work" && pwd)
rm -rf "$work/src" "$work/out"
mkdir -p "$work"/{out,target,registry,npm,tools}

# A clone, so that nothing of the working tree gets into a package.
git clone --quiet --no-checkout "$repo" "$work/src"
git -C "$work/src" checkout --quiet --detach "$commit"
# An upstream script that is already there is checked and not fetched again.
cp -R "$repo/engine/bundled/." "$work/src/engine/bundled/"
"$work/src/packaging/appimage/fetch-tools.sh" "$work/tools"

image=localhost/moonreel-build:bookworm
rust=$(sed -n 's/^channel = "\(.*\)"/\1/p' "$work/src/rust-toolchain.toml")
podman build --quiet --tag "$image" --build-arg "RUST_VERSION=$rust" \
  --file "$work/src/packaging/Containerfile" "$work/src/packaging"
podman run --rm \
  --volume "$work/src:/work/src" \
  --volume "$work/out:/work/out" \
  --volume "$work/target:/work/target" \
  --volume "$work/registry:/opt/cargo/registry" \
  --volume "$work/npm:/root/.npm" \
  --volume "$work/tools:/root/.cache/tauri" \
  --env CARGO_TARGET_DIR=/work/target \
  --workdir /work/src \
  "$image" packaging/in-container.sh
