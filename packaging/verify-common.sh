# SPDX-License-Identifier: GPL-3.0-or-later
# What the checks of the packages share. A verify script sets `what`, sources this file, unpacks
# its package into `$root` and calls what applies. Nothing is written outside the package's folder.
# shellcheck shell=bash

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

fail() {
  echo "FAIL (${what:?}): $*" >&2
  exit 1
}

# Sets `$root`, an empty folder beside the package, which is removed at the end.
unpack_beside() {
  root=$(mktemp -d "$(dirname "$1")/verify.XXXXXX")
  trap 'chmod -R u+w "$root" && rm -rf "$root"' EXIT
}

has_file() {
  [ -s "$root/$1" ] || fail "$1 is missing or empty"
}

is_elf() {
  [ "$(head -c4 "$1" | tail -c3)" = ELF ]
}

check_program() {
  [ -x "$root/usr/bin/moonreel" ] || fail "usr/bin/moonreel is missing"
  ! grep -aq MOONREEL_E2E_ "$root/usr/bin/moonreel" || fail "the program takes the overrides of a test build"
}

# The pack is the one that engine/manifest/bundled.json pins, byte for byte.
check_pack() {
  node - "$repo/engine/manifest/bundled.json" "$root/usr/lib/Moonreel/engine/bundled" <<'END' || fail "the engine pack is not the pinned one"
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const [pinned, bundled] = process.argv.slice(2);
const pin = JSON.parse(fs.readFileSync(pinned, 'utf8'));
const read = (name) => fs.readFileSync(`${bundled}/${pin.id}/${name}`);
for (const [name, sha256] of [['ani-cli', pin.ani_cli.sha256], ['moonreel-bridge.sh', pin.bridge.sha256]]) {
  if (createHash('sha256').update(read(name)).digest('hex') !== sha256) throw new Error(`${name} differs`);
}
if (JSON.parse(read('pack.json')).id !== pin.id) throw new Error('pack.json names another pack');
const packs = fs.readdirSync(bundled, { withFileTypes: true }).filter((one) => one.isDirectory());
if (packs.length !== 1) throw new Error('more than the one pack is bundled');
END
}

# The licence texts that the About page shows.
check_notices() {
  local notices=usr/lib/Moonreel/notices
  has_file $notices/LICENSE
  has_file $notices/THIRD-PARTY-LICENSES.txt
  has_file $notices/third-party.json
  grep -q '^ani-cli ' "$root/$notices/THIRD-PARTY-LICENSES.txt" || fail "ani-cli is not in the third-party list"
}

# Tauri's bundler puts its GStreamer plugin into every .deb and .rpm, ready-built. The notices
# name the crates of this one file (scripts/third-party.mjs): another one needs other notices.
check_gst_plugin() {
  local plugin=usr/lib/Moonreel/gstreamer-1.0/libgsttauriasset.so
  echo "7e94585bd146e20022df4fee574f10967840bae9ded3b5099a13b182cdb0d2f8  $root/$plugin" |
    sha256sum --check --status || fail "$plugin is not the file the notices are of"
  grep -q '^gst-plugin-tauri ' "$root/usr/lib/Moonreel/notices/THIRD-PARTY-LICENSES.txt" ||
    fail "the GStreamer plugin is not in the third-party list"
}

check_desktop_entry() {
  local entries=("$root"/usr/share/applications/*.desktop)
  [ -f "${entries[0]}" ] || fail "there is no desktop entry"
  grep -q '^Exec=moonreel' "${entries[0]}" || fail "the desktop entry does not start moonreel"
  grep -q '^Icon=moonreel$' "${entries[0]}" || fail "the desktop entry has another icon"
  local size
  for size in 32x32 128x128 256x256@2; do
    has_file "usr/share/icons/hicolor/$size/apps/moonreel.png"
  done
}

# Nothing asks for a newer C library than the build image has.
check_glibc() {
  local newest
  newest=$(
    find "$root" -type f -print0 | while IFS= read -r -d '' file; do
      if is_elf "$file"; then objdump -T "$file" 2>/dev/null || true; fi
    done | grep -o 'GLIBC_[0-9][0-9.]*' | sort -Vu | tail -n1
  )
  [ -n "$newest" ] || fail "no program in it asks for a C library"
  printf '%s\n' "$newest" GLIBC_2.36 | sort -VC || fail "something asks for $newest, newer than the build image"
}

# Every library that something in the package is linked with is in it, or in the list of those
# left to the system. The loader cannot tell: where this runs, all of them are installed.
check_libraries() { # <list>
  local needed have missing
  needed=$(
    find "$root" -type f -print0 | while IFS= read -r -d '' file; do
      if is_elf "$file"; then objdump -p "$file"; fi
    done | awk '$1 == "NEEDED" { print $2 }' | LC_ALL=C sort -u
  )
  [ -n "$needed" ] || fail "no program in it is linked with a library"
  # A link counts when what it leads to is inside as well.
  have=$(
    {
      grep -v '^#' "$1"
      find "$root" \( -type f -o -type l \) -print0 | while IFS= read -r -d '' file; do
        case $(realpath -qe "$file") in "$root"/*) echo "${file##*/}" ;; esac
      done
    } | LC_ALL=C sort -u
  )
  missing=$(LC_ALL=C comm -23 <(echo "$needed") <(echo "$have") | tr '\n' ' ')
  [ -z "$missing" ] || fail "linked with, but neither inside nor left to the system: $missing"
}
