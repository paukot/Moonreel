#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Checks the .rpm. Needs rpm and bsdtar, as the build image has them.
#
#   packaging/rpm/verify.sh <package.rpm>
set -euo pipefail

what=rpm
# shellcheck source=packaging/verify-common.sh
. "$(dirname "$0")/../verify-common.sh"

package=$(realpath "${1:?usage: verify.sh <package.rpm>}")
unpack_beside "$package"
rpm -K --nosignature "$package" >/dev/null || fail "its digests do not match"
bsdtar -xf "$package" -C "$root"

check_program
check_pack
check_notices
check_desktop_entry
check_glibc
check_gst_plugin
has_file usr/share/licenses/moonreel/LICENSE
[ ! -e "$root/usr/bin/mpv" ] || fail "it carries an mpv"

requires=$(rpm -qp --requires "$package")
for name in curl 'libc.so.6(GLIBC_2.36)(64bit)' 'libwebkit2gtk-4.1.so.0()(64bit)' 'libgtk-3.so.0()(64bit)'; do
  grep -qxF "$name" <<<"$requires" || fail "Requires lacks $name"
done
recommends=$(rpm -qp --recommends "$package")
for name in mpv yt-dlp ffmpeg xdg-utils; do
  grep -qxF "$name" <<<"$recommends" || fail "Recommends lacks $name"
done

echo "OK: rpm"
