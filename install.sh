#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs, updates, or uninstalls Moonreel on Linux x86-64.
#
#   curl -fsSL https://raw.githubusercontent.com/paukot/Moonreel/main/install.sh | bash
#   curl -fsSL https://raw.githubusercontent.com/paukot/Moonreel/main/install.sh | bash -s -- --uninstall
#
# On Arch Linux (and Arch-based distros with pacman + makepkg), installs a native pacman package
# (`moonreel-bin`) so dependencies are tracked and `sudo pacman -R moonreel-bin` cleanly removes it.
# On other Linux distros and Steam Deck, installs the AppImage (or portable .tar.gz) under ~/.local.
set -euo pipefail

REPO="paukot/Moonreel"
FORMAT="auto"
VERSION=""
ACTION="install"

usage() {
  cat <<'EOF'
Moonreel installer & updater (Linux x86-64)

Usage:
  install.sh [options]

Options:
  --format auto|pacman|appimage|tar.gz  Install method (default: auto)
  --version vX.Y.Z                      Install a specific release tag (default: latest)
  --uninstall                           Uninstall Moonreel (keeps your data & anime folders)
  -h, --help                            Show this help
EOF
}

die() {
  echo "moonreel-install: $*" >&2
  exit 1
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || die "missing required command: $1"
}

while [ $# -gt 0 ]; do
  case "$1" in
    --format)
      [ $# -ge 2 ] || die "--format requires a value (auto|pacman|appimage|tar.gz)"
      FORMAT="$2"
      shift 2
      ;;
    --version)
      [ $# -ge 2 ] || die "--version requires a tag (e.g. v0.1.0)"
      VERSION="$2"
      shift 2
      ;;
    --uninstall)
      ACTION="uninstall"
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      die "unknown option: $1 (try --help)"
      ;;
  esac
done

case "$FORMAT" in
  auto|pacman|appimage|tar.gz) ;;
  *) die "invalid --format '$FORMAT' (expected: auto, pacman, appimage, or tar.gz)" ;;
esac

run_tty() {
  # It is there also without a terminal, and then only opening it fails.
  if { : </dev/tty; } 2>/dev/null; then
    "$@" </dev/tty
  else
    "$@"
  fi
}

is_arch_with_pacman() {
  [ "$(id -u)" -ne 0 ] || return 1
  command -v pacman >/dev/null 2>&1 || return 1
  command -v makepkg >/dev/null 2>&1 || return 1
  [ -r /etc/os-release ] || return 1
  local id="" id_like=""
  # shellcheck disable=SC1091
  . /etc/os-release
  id="${ID:-}"
  id_like="${ID_LIKE:-}"
  # SteamOS ships a read-only rootfs where pacman installs are wiped on OS update.
  [ "$id" != "steamos" ] || return 1
  case " $id $id_like " in
    *" arch "*) return 0 ;;
    *) return 1 ;;
  esac
}

uninstall_moonreel() {
  local removed=0

  if command -v pacman >/dev/null 2>&1; then
    for pkg in moonreel-bin moonreel; do
      if pacman -Q "$pkg" >/dev/null 2>&1; then
        echo "Removing pacman package $pkg..."
        run_tty sudo pacman -R "$pkg"
        removed=1
      fi
    done
  fi

  local data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
  local bin_dir="$HOME/.local/bin"
  local targets=(
    "$data_dir/moonreel"
    "$bin_dir/moonreel"
    "$data_dir/applications/moonreel.desktop"
    "$data_dir/applications/dev.moonreel.client.links.desktop"
    "$data_dir/icons/hicolor/128x128/apps/moonreel.png"
    "$data_dir/icons/hicolor/256x256@2/apps/moonreel.png"
    "$data_dir/icons/hicolor/32x32/apps/moonreel.png"
  )
  for target in "${targets[@]}"; do
    if [ -e "$target" ] || [ -L "$target" ]; then
      rm -rf "$target"
      removed=1
    fi
  done

  if command -v update-desktop-database >/dev/null 2>&1 && [ -d "$data_dir/applications" ]; then
    update-desktop-database "$data_dir/applications" >/dev/null 2>&1 || true
  fi

  if [ "$removed" -eq 1 ]; then
    echo "Moonreel has been uninstalled."
    echo "Your library database (~/.local/share/dev.moonreel.client/) and anime folders were left untouched."
  else
    echo "Moonreel does not appear to be installed."
  fi
}

if [ "$ACTION" = "uninstall" ]; then
  uninstall_moonreel
  exit 0
fi

[ "$(uname -s)" = "Linux" ] || die "Moonreel currently supports Linux x86-64 only"
[ "$(uname -m)" = "x86_64" ] || die "Moonreel currently supports x86_64 only (detected: $(uname -m))"
need_cmd curl
need_cmd sha256sum

if [ "$FORMAT" = "auto" ]; then
  if is_arch_with_pacman; then
    FORMAT="pacman"
  elif [ -e /dev/fuse ]; then
    FORMAT="appimage"
  else
    FORMAT="tar.gz"
  fi
fi

if [ -z "$VERSION" ]; then
  echo "Checking latest Moonreel release..."
  # Uses /releases (not /releases/latest) so alpha pre-releases are found too.
  api_json=$(curl -fsSL -H "Accept: application/vnd.github+json" "https://api.github.com/repos/$REPO/releases?per_page=20")
  # Reads to the end: awk that left after the first one would end printf by a signal, and with
  # `pipefail` this script too, without a word. The list has no drafts, which only a member sees.
  VERSION=$(printf '%s\n' "$api_json" | awk '
    !found && /"tag_name"[[:space:]]*:/ {
      sub(/.*"tag_name"[[:space:]]*:[[:space:]]*"/, "")
      sub(/".*/, "")
      print
      found = 1
    }
  ')
  [ -n "$VERSION" ] || die "could not find a published release for $REPO"
fi

VER="${VERSION#v}"
BASE_URL="https://github.com/$REPO/releases/download/$VERSION"
TMP=$(mktemp -d "${TMPDIR:-/tmp}/moonreel-install.XXXXXX")
trap 'rm -rf "$TMP"' EXIT

verify_sha256() {
  local file="$1"
  echo "Verifying SHA-256 checksum for $file..."
  (
    cd "$TMP"
    grep -F "  $file" SHA256SUMS | sha256sum -c --status
  ) || die "SHA-256 checksum verification failed for $file"
}

echo "Installing Moonreel $VERSION ($FORMAT)..."
curl -fsSL "$BASE_URL/SHA256SUMS" -o "$TMP/SHA256SUMS"

install_pacman() {
  need_cmd pacman
  need_cmd makepkg
  local deb="Moonreel_${VER}_amd64.deb"
  echo "Downloading $deb..."
  curl -fL --progress-bar "$BASE_URL/$deb" -o "$TMP/$deb"
  verify_sha256 "$deb"

  mkdir -p "$TMP/pkg"
  mv "$TMP/$deb" "$TMP/pkg/$deb"
  cat >"$TMP/pkg/PKGBUILD" <<EOF
pkgname=moonreel-bin
pkgver=${VER}
pkgrel=1
pkgdesc='A local-first desktop anime library and player wrapper'
arch=('x86_64')
url='https://github.com/${REPO}'
license=('GPL-3.0-or-later')
depends=('webkit2gtk-4.1' 'gtk3' 'mpv')
optdepends=('ffmpeg: per-episode video frame previews'
  'syncplay: watching with others'
  'vlc: VLC as the player')
provides=("moonreel=\$pkgver")
conflicts=('moonreel')
options=('!strip' '!debug')
source=('${deb}')
sha256sums=('SKIP')

package() {
  bsdtar -xf "\$srcdir/data.tar."* -C "\$pkgdir"
  install -Dm644 "\$pkgdir/usr/share/doc/moonreel/copyright" "\$pkgdir/usr/share/licenses/\$pkgname/LICENSE"
  rm -rf "\$pkgdir/usr/share/doc"
}
EOF

  echo "Building and installing pacman package moonreel-bin..."
  (
    cd "$TMP/pkg"
    run_tty makepkg -si
  )
  echo ""
  echo "Moonreel $VERSION installed via pacman (package: moonreel-bin)."
  echo "To uninstall later: sudo pacman -R moonreel-bin"
}

install_desktop_files() {
  local exec_path="$1"
  local icon_src="$2"
  local data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"

  mkdir -p "$data_dir/applications" "$data_dir/icons/hicolor/128x128/apps"
  if [ -n "$icon_src" ] && [ -f "$icon_src" ]; then
    cp "$icon_src" "$data_dir/icons/hicolor/128x128/apps/moonreel.png"
  fi
  cat >"$data_dir/applications/moonreel.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Moonreel
Comment=Local-first desktop anime library and player wrapper
Exec=${exec_path} %U
Icon=moonreel
Categories=AudioVideo;Video;Player;
Terminal=false
MimeType=x-scheme-handler/moonreel;
StartupWMClass=moonreel
EOF
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$data_dir/applications" >/dev/null 2>&1 || true
  fi
}

install_appimage() {
  local image="Moonreel_${VER}_amd64.AppImage"
  echo "Downloading $image..."
  curl -fL --progress-bar "$BASE_URL/$image" -o "$TMP/$image"
  verify_sha256 "$image"

  local data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
  local install_dir="$data_dir/moonreel"
  local bin_dir="$HOME/.local/bin"
  mkdir -p "$install_dir" "$bin_dir"
  chmod +x "$TMP/$image"

  local icon_src=""
  if (cd "$TMP" && "./$image" --appimage-extract "usr/share/icons/hicolor/128x128/apps/moonreel.png" >/dev/null 2>&1); then
    icon_src="$TMP/squashfs-root/usr/share/icons/hicolor/128x128/apps/moonreel.png"
  fi

  mv -f "$TMP/$image" "$install_dir/Moonreel.AppImage"
  ln -sf "$install_dir/Moonreel.AppImage" "$bin_dir/moonreel"
  install_desktop_files "$bin_dir/moonreel" "$icon_src"

  echo ""
  echo "Moonreel $VERSION installed to $install_dir/Moonreel.AppImage."
  echo "Run 'moonreel' or launch it from your application menu."
  echo "To uninstall later: curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- --uninstall"
  case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) echo "Note: add $bin_dir to your PATH to run 'moonreel' from the terminal." ;;
  esac
}

install_tarball() {
  need_cmd tar
  local tarball="Moonreel_${VER}_linux-x86_64.tar.gz"
  echo "Downloading $tarball..."
  curl -fL --progress-bar "$BASE_URL/$tarball" -o "$TMP/$tarball"
  verify_sha256 "$tarball"

  local data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
  local install_dir="$data_dir/moonreel"
  local bin_dir="$HOME/.local/bin"
  mkdir -p "$install_dir" "$bin_dir"

  rm -rf "$install_dir/app"
  mkdir -p "$install_dir/app"
  tar -xzf "$TMP/$tarball" -C "$install_dir/app" --strip-components=1
  chmod +x "$install_dir/app/AppRun"
  ln -sf "$install_dir/app/AppRun" "$bin_dir/moonreel"

  local icon_src="$install_dir/app/usr/share/icons/hicolor/128x128/apps/moonreel.png"
  install_desktop_files "$bin_dir/moonreel" "$icon_src"

  echo ""
  echo "Moonreel $VERSION extracted to $install_dir/app."
  echo "Run 'moonreel' or launch it from your application menu."
  echo "To uninstall later: curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- --uninstall"
  case ":$PATH:" in
    *":$bin_dir:"*) ;;
    *) echo "Note: add $bin_dir to your PATH to run 'moonreel' from the terminal." ;;
  esac
}

case "$FORMAT" in
  pacman) install_pacman ;;
  appimage) install_appimage ;;
  tar.gz) install_tarball ;;
esac
