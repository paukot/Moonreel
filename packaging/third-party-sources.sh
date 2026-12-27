#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Writes THIRD-PARTY-SOURCES.md for an AppImage: every program and library in it that was not
# built here, with where its source is (docs/13-legal-and-distribution.md, Licence). Runs in the
# build image, whose package database knows where each file came from.
#
#   packaging/third-party-sources.sh <unpacked AppImage> <output file>
set -euo pipefail

root=${1:?usage: third-party-sources.sh <unpacked AppImage> <output file>}
out=${2:?usage: third-party-sources.sh <unpacked AppImage> <output file>}

fail() {
  echo "third-party-sources: $*" >&2
  exit 1
}

# The package that owns the file of the system that `linuxdeploy` or the bundler copied. It
# flattens the folders of libraries and takes the name one is linked by, which may be a link, so a
# program or library is also looked for by its name alone. Anything else keeps its folder.
owners_of() { # <path below the AppImage> <whether it is a program or library>
  local rel=$1 name=${1##*/} is_elf=$2 candidate real found
  local candidates=("/$rel" "/usr/lib/x86_64-linux-gnu/${rel#usr/lib/}")
  ! "$is_elf" || candidates+=("/usr/lib/x86_64-linux-gnu/$name" "/lib/x86_64-linux-gnu/$name" "/usr/bin/$name")
  for candidate in "${candidates[@]}"; do
    [ -e "$candidate" ] || continue
    real=$(readlink -f "$candidate")
    # The database may name the folder as it was before /usr was merged.
    found=$(dpkg -S "$real" 2>/dev/null || dpkg -S "${real#/usr}" 2>/dev/null) || continue
    break
  done
  if [ -z "${found:-}" ]; then
    "$is_elf" && found=$(dpkg -S "*/$name" 2>/dev/null) || return 0
  fi
  sed -n 's|: /.*||p' <<<"$found" | tr -d ' ' | tr ',' '\n' | cut -d: -f1 | sort -u
}

# What Debian did not ship: Moonreel's own files, what starts it (listed by hand below), what is
# made from the system's data while the image is put together, and the licence texts.
is_not_from_debian() { # <path below the AppImage>
  case $1 in
    usr/bin/moonreel | usr/lib/Moonreel/* | usr/share/applications/Moonreel.desktop) ;;
    usr/share/icons/hicolor/*/apps/moonreel.png | Moonreel.png) ;;
    AppRun | AppRun.wrapped | apprun-hooks/*) ;;
    usr/share/glib-2.0/schemas/gschemas.compiled | usr/lib/gtk-3.0/3.0.0/immodules.cache) ;;
    usr/lib/gio/modules/giomodule.cache | usr/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache) ;;
    usr/share/doc/* | usr/share/common-licenses/*) ;;
    *) return 1 ;;
  esac
}

declare -A packages
while IFS= read -r -d '' file; do
  rel=${file#"$root"/}
  ! is_not_from_debian "$rel" || continue
  is_elf=false
  [ "$(head -c4 "$file" | tail -c3)" != ELF ] || is_elf=true
  owners=$(owners_of "$rel" "$is_elf")
  [ -n "$owners" ] || fail "no package of the build image owns $rel"
  for owner in $owners; do
    packages[$owner]=1
  done
done < <(find "$root" -type f -print0)

rows=$(
  for package in "${!packages[@]}"; do
    dpkg-query -W -f='${source:Package} ${source:Version} ${Package}\n' "$package"
  done | sort | awk '
    { key = $1 " " $2; binaries[key] = binaries[key] (binaries[key] ? " " : "") $3 }
    END { for (key in binaries) print key "|" binaries[key] }
  ' | sort | while IFS='|' read -r source binaries; do
    name=${source% *}
    version=${source#* }
    printf '| %s | %s | %s | https://snapshot.debian.org/package/%s/%s/ |\n' \
      "$name" "$version" "$binaries" "$name" "${version//:/%3A}"
  done
)

cat >"$out" <<END
# Sources of what the Moonreel AppImage carries

Moonreel itself is under GPL-3.0-or-later; its source is the tagged commit of the release.
What the program is compiled from is listed, with its licences, inside the app under Settings,
About.

## From Debian 12

The libraries and programs below are Debian's builds. \`linuxdeploy\` strips them and sets where
they look for each other. In the WebKitGTK libraries the bundler also writes \`././\` where they say
\`/usr\`, so that they find their helper programs inside the image. Nothing else in them is
changed. Each link has the source of that version.
Their licence texts are in the AppImage under \`usr/share/doc/<package>/copyright\`.

| Source package | Version | Packages in the AppImage | Source |
|---|---|---|---|
$rows

## Not from Debian

Their licence texts are in the AppImage under \`usr/share/doc/appimage-parts/\`. The versions of
musl, zlib, zstd and mimalloc are those that Alpine 3.21, which the runtime is built on, had on
the day of its release.

| Part | Source |
|---|---|
| \`AppRun.wrapped\` (AppImageKit, MIT) | https://github.com/AppImage/AppImageKit |
| \`AppRun\`, the script that starts it (linuxdeploy, MIT) | https://github.com/linuxdeploy/linuxdeploy |
| \`apprun-hooks/linuxdeploy-plugin-gtk.sh\` (MIT) | https://github.com/tauri-apps/tauri/tree/tauri-cli-v2.13.1/crates/tauri-bundler/src/bundle/linux/appimage |
| AppImage runtime, release 20251108 (MIT) | https://github.com/AppImage/type2-runtime/tree/20251108 |
| In the runtime: libfuse 3.15.0 (LGPL-2.1), as the runtime's \`patches/libfuse\` change it | https://github.com/libfuse/libfuse/tree/fuse-3.15.0 |
| In the runtime: squashfuse 0.5.2 (BSD-2-Clause) | https://github.com/vasi/squashfuse/tree/0.5.2 |
| In the runtime: musl 1.2.5 (MIT) | https://musl.libc.org/releases/musl-1.2.5.tar.gz |
| In the runtime: zstd 1.5.6 (BSD-3-Clause) | https://github.com/facebook/zstd/tree/v1.5.6 |
| In the runtime: zlib 1.3.1 (Zlib) | https://github.com/madler/zlib/tree/v1.3.1 |
| In the runtime: mimalloc 2.1.7 (MIT) | https://github.com/microsoft/mimalloc/tree/v2.1.7 |
| ani-cli (GPL-3.0-or-later), unchanged | https://github.com/pystardust/ani-cli |
END
