#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Checks an AppImage that was built in the build image, and runs there.
#
#   packaging/appimage/verify.sh <AppImage> <THIRD-PARTY-SOURCES.md>
set -euo pipefail

what=AppImage
# shellcheck source=packaging/verify-common.sh
. "$(dirname "$0")/../verify-common.sh"

image=$(realpath "${1:?usage: verify.sh <AppImage> <THIRD-PARTY-SOURCES.md>}")
sources=$(realpath "${2:?usage: verify.sh <AppImage> <THIRD-PARTY-SOURCES.md>}")
unpack_beside "$image"
(cd "$root" && "$image" --appimage-extract >/dev/null)
folder=$root
root=$folder/squashfs-root
trap 'chmod -R u+w "$folder" && rm -rf "$folder"' EXIT

check_program
check_pack
check_notices
check_desktop_entry
check_glibc
check_libraries "$(dirname "$0")/system-libraries.txt"

# mpv comes with its libraries and finds them by itself, not by an environment variable.
mpv=$root/usr/bin/mpv
[ -x "$mpv" ] || fail "usr/bin/mpv is missing"
# shellcheck disable=SC2016 # the linker's own word, not a variable of this shell
grep -qF '[$ORIGIN/../lib]' <<<"$(readelf -d "$mpv")" || fail "mpv does not look for its libraries beside it"
answer=$(env -i "$mpv" --no-config --version) || fail "mpv does not start"
version=$(sed -n '1s/^mpv v\{0,1\}\([0-9][0-9.]*\).*/\1/p' <<<"$answer")
[ -n "$version" ] || fail "mpv names no version: ${answer%%$'\n'*}"
printf '%s\n' 0.35 "$version" | sort -VC || fail "mpv $version is older than 0.35"
! grep -rqa -e '--enable-nonfree' "$root/usr/lib" || fail "a library was built with non-free parts"

# The video drivers, and what has to match them, are the system's.
for name in 'libva.so*' 'libva-*.so*' 'libvdpau.so*' 'libwayland-client.so*' 'libGL.so*' 'libEGL.so*' 'libdrm.so*'; do
  [ -z "$(find "$root" -name "$name" -print -quit)" ] || fail "$name is inside"
done

# Every Debian package in the list of sources comes with its licence text.
packages=$(awk -F'|' '$5 ~ /snapshot\.debian\.org/ { print $4 }' "$sources")
[ -n "$packages" ] || fail "the list of sources names no package"
missing=()
for package in $packages; do
  [ -s "$root/usr/share/doc/$package/copyright" ] || missing+=("$package")
done
[ ${#missing[@]} -eq 0 ] || fail "no licence text for: ${missing[*]}"

# And the texts of the parts that are not Debian's: what starts the app and what is linked into
# the AppImage runtime.
for text in "$(dirname "$0")"/licences/*.txt; do
  cmp -s "$text" "$root/usr/share/doc/appimage-parts/${text##*/}" || fail "the licence text ${text##*/} is not inside"
done

echo "OK: AppImage, mpv $version"
