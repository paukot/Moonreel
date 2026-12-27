#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Builds the AppImage, the .deb and the .rpm of a commit in the build image and checks them
# (docs/11-platforms-and-packaging.md, Linux packages). Needs Podman, without root, and git and
# curl. Nothing is installed, and everything it writes is in the work folder, but for the image.
#
#   packaging/build-linux.sh <work folder> [<commit>]    the packages are left in <work folder>/out
#
# With MOONREEL_PUBLISH=1 they are to be published, and a build without the keys fails. No secret
# gets in here: the AppImage is signed afterwards (docs/12-updates.md, Releasing the app).
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd -P)
work=$(realpath -m -- "${1:?usage: build-linux.sh <work folder> [<commit>]}")
commit=$(git -C "$repo" rev-parse --verify "${2:-HEAD}^{commit}")

refuse() {
  echo "build-linux: $work $1. Give a new folder outside the repository." >&2
  exit 1
}
# Folders in the work folder are deleted, so only one of the script's own will do: a new or an
# empty one, or one it has left its mark in.
mark=.moonreel-build
case $work/ in "$repo"/*) refuse "is in the repository" ;; esac
# The other way round, as for the script of the clone in a work folder.
case $repo/ in "$work"/*) refuse "holds the repository" ;; esac
if [ -e "$work" ] && [ ! -f "$work/$mark" ]; then
  entries=$(ls -A -- "$work")
  [ -z "$entries" ] || refuse "holds files that this script did not put there"
fi
mkdir -p "$work"
touch "$work/$mark"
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
# No layer older than a day is taken again, so that the packages carry what Debian has fixed
# since the last build.
podman build --quiet --cache-ttl=24h --tag "$image" --build-arg "RUST_VERSION=$rust" \
  --file "$work/src/packaging/Containerfile" "$work/src/packaging"
# Without labels: on a system with SELinux the container could not read its mounted folders, and
# labelling them anew would change the host's.
podman run --rm --security-opt label=disable \
  --volume "$work/src:/work/src" \
  --volume "$work/out:/work/out" \
  --volume "$work/target:/work/target" \
  --volume "$work/registry:/opt/cargo/registry" \
  --volume "$work/npm:/root/.npm" \
  --volume "$work/tools:/root/.cache/tauri" \
  --env CARGO_TARGET_DIR=/work/target \
  --env MOONREEL_PUBLISH \
  --workdir /work/src \
  "$image" packaging/in-container.sh
