#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Checks the .deb. Needs dpkg-deb, as the build image has it.
#
#   packaging/deb/verify.sh <package.deb>
set -euo pipefail

what=deb
# shellcheck source=packaging/verify-common.sh
. "$(dirname "$0")/../verify-common.sh"

package=$(realpath "${1:?usage: verify.sh <package.deb>}")
unpack_beside "$package"
dpkg-deb -x "$package" "$root"

check_program
check_pack
check_notices
check_desktop_entry
check_glibc
check_gst_plugin
has_file usr/share/doc/moonreel/copyright
[ ! -e "$root/usr/bin/mpv" ] || fail "it carries an mpv"

names() { # <field>: one name per line
  dpkg-deb -f "$package" "$1" | tr ',' '\n' | sed 's/^ *//; s/ *$//'
}
for name in curl 'libc6 (>= 2.36)' libwebkit2gtk-4.1-0 libgtk-3-0; do
  grep -qxF "$name" < <(names Depends) || fail "Depends lacks $name"
done
for name in mpv yt-dlp ffmpeg xdg-utils; do
  grep -qxF "$name" < <(names Recommends) || fail "Recommends lacks $name"
done

echo "OK: deb"
