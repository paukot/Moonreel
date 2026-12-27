#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Puts the programs that Tauri's bundler makes an AppImage with into its cache folder, by
# checksum. The bundler downloads what is missing there and checks nothing, so they are there
# before it runs. The list belongs to the version of @tauri-apps/cli in package-lock.json.
#
#   packaging/appimage/fetch-tools.sh <folder>           fetch into <folder>, checked
#   packaging/appimage/fetch-tools.sh --check <folder>   refuse any other file in <folder>
set -euo pipefail

# <path below the folder> <SHA-256> <address>
TOOLS='
AppRun-x86_64 f30140a43a0a59e46db21bdefdf749b9e9f2c6946e92afabbacf98b8ae73fb4f https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-x86_64
linuxdeploy-07333c6-x86_64/linuxdeploy-07333c6-x86_64.AppImage 36a2d7e274d12e1050d0e9ecfe11d339ed54720b2bec464c286d53f8b07f5c62 https://github.com/tauri-apps/binary-releases/releases/download/linuxdeploy-07333c6/linuxdeploy-x86_64.AppImage
linuxdeploy-plugin-appimage-x86_64/linuxdeploy-plugin-appimage.AppImage 992d502a248e14ab185448ddf6f6e7d25558cb84d4623c354c3af350c25fccb3 https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/1-alpha-20250213-1/linuxdeploy-plugin-appimage-x86_64.AppImage
runtime-x86_64 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
'

fail() {
  echo "fetch-tools: $*" >&2
  exit 1
}

is_pinned() { # <file> <sha256>
  [ -f "$1" ] && [ "$(sha256sum <"$1" | cut -d' ' -f1)" = "$2" ]
}

check_only=false
if [ "${1:-}" = --check ]; then
  check_only=true
  shift
fi
folder=${1:?usage: fetch-tools.sh [--check] <folder>}
mkdir -p "$folder"

if "$check_only"; then
  while IFS= read -r -d '' found; do
    name=${found#"$folder"/}
    # The plugin that the bundler carries in itself and writes here, not downloaded
    # (scripts/third-party.mjs lists it).
    case $name in gstreamer-1.0/*) continue ;; esac
    sha=$(awk -v name="$name" '$1 == name { print $2 }' <<<"$TOOLS")
    [ -n "$sha" ] || fail "the bundler brought a file that is not pinned: $name"
    is_pinned "$found" "$sha" || fail "$name is not the pinned file"
  done < <(find "$folder" -type f -print0)
  exit 0
fi

while read -r name sha url; do
  [ -n "$name" ] || continue
  target="$folder/$name"
  is_pinned "$target" "$sha" && continue
  mkdir -p "$(dirname "$target")"
  curl -fsSL --output "$target.part" "$url"
  is_pinned "$target.part" "$sha" || fail "$url is not the pinned file"
  chmod +x "$target.part"
  mv "$target.part" "$target"
done <<<"$TOOLS"
