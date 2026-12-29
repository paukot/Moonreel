#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# What packaging/build-linux.sh runs inside the build image, in a clone of the commit: builds the
# AppImage, the .deb and the .rpm into /work/out and checks them.
set -euo pipefail

out=/work/out
tools=/root/.cache/tauri
export LDAI_RUNTIME_FILE=$tools/runtime-x86_64
# Left to the system the AppImage runs on: these look for the video drivers where the build
# image has them.
export LINUXDEPLOY_EXCLUDED_LIBRARIES='libva.so*;libva-*.so*;libvdpau.so*'
# The TLS code is the one of Cargo.lock, whatever the image has.
export AWS_LC_SYS_USE_SYSTEM=0

npm ci --no-audit --no-fund
rm -rf "$CARGO_TARGET_DIR/release/bundle"
# The licence texts of the build image's packages go into the AppImage: `linuxdeploy` misses
# those of the libraries it is told of by their folder before /usr was merged.
licences=$(dpkg-query -W -f='${Package}\n' | while read -r package; do
  [ ! -s "/usr/share/doc/$package/copyright" ] || echo "/usr/share/doc/$package/copyright"
done | node -e 'const files = require("node:fs").readFileSync(0, "utf8").split("\n").filter(Boolean);
console.log(JSON.stringify({ bundle: { linux: { appimage: { files: Object.fromEntries(files.map((one) => [one, one])) } } } }))')
npm run tauri build -- --bundles deb,rpm,appimage \
  --config packaging/appimage/tauri.appimage.conf.json --config "$licences" -- --locked
packaging/appimage/fetch-tools.sh --check "$tools"

bundle=$CARGO_TARGET_DIR/release/bundle
cp "$bundle"/appimage/*.AppImage "$bundle"/deb/*.deb "$bundle"/rpm/*.rpm "$out/"

images=("$out"/*.AppImage)
(cd "$out" && "${images[0]}" --appimage-extract >/dev/null)
packaging/third-party-sources.sh "$out/squashfs-root" "$out/THIRD-PARTY-SOURCES.md"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
mv "$out/squashfs-root" "$out/Moonreel_${version}_linux-x86_64"
tar -C "$out" -czf "$out/Moonreel_${version}_linux-x86_64.tar.gz" "Moonreel_${version}_linux-x86_64"
rm -rf "$out/Moonreel_${version}_linux-x86_64"

packaging/appimage/verify.sh "$out"/*.AppImage "$out/THIRD-PARTY-SOURCES.md"
packaging/deb/verify.sh "$out"/*.deb
packaging/rpm/verify.sh "$out"/*.rpm
(cd "$out" && sha256sum -- *.AppImage *.tar.gz *.deb *.rpm >SHA256SUMS)
