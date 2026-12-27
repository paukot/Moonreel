#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Checks a package that one of the two PKGBUILDs made. Needs bsdtar and node, as an Arch system
# that built it has them. The C library is not looked at: it is that system's.
#
#   packaging/aur/verify.sh <package.pkg.tar.zst>
set -euo pipefail

what=AUR
# shellcheck source=packaging/verify-common.sh
. "$(dirname "$0")/../verify-common.sh"

package=$(realpath "${1:?usage: verify.sh <package.pkg.tar.zst>}")
unpack_beside "$package"
bsdtar -xf "$package" -C "$root"

name=$(sed -n 's/^pkgname = //p' "$root/.PKGINFO")
case $name in moonreel | moonreel-bin) ;; *) fail "it is the package $name" ;; esac
check_program
check_pack
check_notices
check_desktop_entry
# What is made of the .deb has what the bundler put into it.
[ "$name" = moonreel ] || check_gst_plugin
has_file "usr/share/licenses/$name/LICENSE"
[ ! -e "$root/usr/bin/mpv" ] || fail "it carries an mpv"
for dependency in webkit2gtk-4.1 gtk3 mpv curl; do
  grep -qxF "depend = $dependency" "$root/.PKGINFO" || fail "it does not depend on $dependency"
done

echo "OK: $name"
