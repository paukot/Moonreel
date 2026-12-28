> **2026-12-28 Local-Library Pivot:** Only player binaries (`mpv`, `vlc`, `syncplay`, or a
> custom command) are discovered by `crates/tools`. `curl`, `curl-impersonate`, `yt-dlp`,
> `ffmpeg` and managed tool downloads are retired.

# 11. Platforms and packaging

Decisions: platforms [D4](17-decisions.md), distribution [D3](17-decisions.md), managed tools [G11](17-decisions.md).

Tauri packaging facts below were read from Tauri 2's documentation on 2026-12-25.

## Support matrix

Moonreel supports Linux on x86-64, with glibc 2.36 or newer, on every distribution
([D4](17-decisions.md)).

| Platform | Shipped as | WebView |
|---|---|---|
| Linux x86-64 | AppImage, `.deb`, `.rpm`, AUR | WebKitGTK 4.1 (bundled in the AppImage, the system's for packages) |
| Steam Deck (SteamOS 3) | The same AppImage | Bundled |

The release checklist ([15](15-testing.md#release-checklist)) is run on both, and bugs block a
release. Other systems and architectures are not built or tested.

## What is needed at run time

| Need | Where it comes from |
|---|---|
| POSIX shell, sed, grep and friends | System |
| curl | System (`curl` package) |
| curl-impersonate (optional) | Managed download or system |
| mpv (external player) | System package, Flatpak, or the copy inside the AppImage |
| libmpv (in-window player) | System `libmpv.so.2` for packages; bundled in the AppImage |
| yt-dlp | System or managed |
| ffmpeg (and ffprobe) | System or managed |
| VLC, Syncplay | Found only; never installed by Moonreel |
| Keychain | Secret Service (optional) |

## Tools

How `crates/tools` finds, installs and checks external programs.

### Discovery

For each tool, in this order; the first that passes the version check wins:

1. The path set by the user in settings.
2. The system: `PATH`, then the known places in the table below.
3. Moonreel's managed copy in `<data>/tools/<tool>/<version>/files/`.
4. A copy bundled inside the app: the `mpv` executable of the AppImage, `usr/bin/mpv` in the
   image. It comes after the Flatpak too, and its path is never saved as a setting.

System copies come before managed ones ([G11](17-decisions.md)) so that a tool the user
keeps up to date is the one used. `libmpv` for the in-window player is not discovered
this way: it is always the library the app was linked against or carries (the row in the
table above).

Inside an AppImage `PATH` begins with folders of the image. Every entry below `$APPDIR` is
taken out before the search, or a program of the image would count as one of the system. The
engine and the download tools get the same `PATH`.

Known places:

| Tool | Extra places checked |
|---|---|
| mpv | Flatpak `io.mpv.Mpv` (system and user installs) |
| Syncplay | See [05](05-player.md#launch-only-back-ends-vlc-syncplay-custom) |
| curl-impersonate | The names ani-cli 5.2.4 looks for: `curl_firefox135`, `curl_chrome136`, `curl_chrome116`, `curl_ff117` |

`vlc` and `syncplay` are looked for on `PATH` under those names. VLC is asked its
version; Syncplay is not, as asking it can open its window. The Flatpak mpv is looked for where
no other is found, before the AppImage's own, or alone while `players.mpv_flatpak` is on, and is
asked by `flatpak run io.mpv.Mpv --version`, with `XDG_DATA_HOME` and `FLATPAK_USER_DIR` where
they are set: a user installation moved by one of them is not found without it.

Version checks: run `<tool> --version` (ffmpeg: `-version`; 5-second limit) and parse the first line. For mpv and
VLC that line has to start with their name, in any case: a program chosen by hand may be
another one that answers with a number. yt-dlp answers with its version and nothing else, so
anything else is another program. The
environment holds only `PATH`, `HOME`, `TMPDIR` and `TEMP` (a yt-dlp in one file unpacks itself
there at every start) and the two variables of Flatpak above: no
proxy, as nothing is asked of the network. A copy that fails to run is passed over. One that runs but names no version number, such as a development build
of mpv, is accepted with an unknown version, except as yt-dlp. `sh`, `sed` and `grep` are not asked: dash has
no `--version`, and nothing depends on their version. When only copies below the minimum
exist, the first of them is reported as too old.

| Tool | Minimum | Why |
|---|---|---|
| mpv | 0.35 | JSON IPC features used in [05](05-player.md#protocol). Spike S4 passed them on 0.34.1 to 0.42; nothing older was tried |
| libmpv | client API 2.0 (`libmpv.so.2`) | Render API |
| yt-dlp | 2024.01.01 | `--progress-template` and stable HLS fragment retry behaviour |
| ffmpeg | 5.0 | `-extension_picky` exists only from 7.1; Moonreel passes it only when the version has it |

Results are cached for the session and refreshed when the Tools page opens, when a tool
fails to start, and at app start.

### Managed installs

[G11](17-decisions.md): a missing tool is offered as a per-user download.

1. The signed engine manifest ([12](12-updates.md#the-manifest)) lists, per tool, OS and
   architecture (only `linux` and `x86_64` are built for): version, URLs, SHA-256, size, archive type, what of the archive is kept, its
   unpacked size, and the name and path of each program inside.
2. Moonreel downloads to a folder `<data>/tools/.partial/moonreel-…/`, verifies the SHA-256 while it downloads,
   unpacks there, marks files executable and runs the version check of every program it
   needs. Only then `installed.json` is written beside the files and the folder is renamed to
   `<data>/tools/<tool>/<version>/`. A folder without that record is never used.
3. A failed checksum deletes the file and tries the next URL.
4. The copy installed last is the one in use. Older ones, and what was not finished, are deleted
   at the next start: a download may still run with them. Only what Moonreel made is deleted, a
   copy with its record or a folder of `.partial` with its prefix. Anything else under
   `tools` stays.
5. Nothing is installed system-wide, nothing needs administrator rights, and "Remove" on
   the Tools page deletes the copies Moonreel installed. Their records are renamed to
   `removed.json` first, so that a copy whose files cannot all go is still known at the next
   start. yt-dlp and ffmpeg are not removed while downloads run,
   or wait in a queue that is not paused.
6. A build without manifest keys trusts no list ([12](12-updates.md#keys)): it says that it
   cannot install tools, and shows the package command and "Choose a file…".
7. A file chosen by hand is checked as a copy that is found is. Beside ffmpeg there has to be
   a working ffprobe, and a curl-impersonate has to have one of its names in a folder that can be
   part of `PATH`. The script looks for its first name in every folder of `PATH` before it
   looks for the second, so a file with a better name wins wherever it lies, also over one in
   the folder that Moonreel puts first. A chosen file that would lose is refused
   (`setup.other_first`). If the better one appears later, or the script would take a copy that
   does not work, that copy is what the status names. The same holds for Moonreel's own copy.

Moonreel never runs a tool's own self-updater (`yt-dlp -U` is never called).

| Tool | What is downloaded |
|---|---|
| mpv | Not managed: package manager command shown; the AppImage carries its own |
| yt-dlp | `yt-dlp_linux.zip`, the program in a folder: the single file `yt-dlp_linux` unpacks itself into the temporary folder at every start |
| ffmpeg + ffprobe | The GPL build "with shared parts" of `FFmpeg-Builds/FFmpeg-Builds`, which ffmpeg.org's download page links; or the package manager |
| curl-impersonate | Release archive of `lexiforest/curl-impersonate`. It has the first three of the names above |

Archive handling: `.zip`, `.tar.gz` and `.tar.xz` are unpacked in-process with the crates
in [19](19-stack.md#rust). Moonreel writes each entry itself.
Absolute names, `..`, a name that comes twice and anything other than a file or a folder
make it refuse the whole archive, also when the entry would not be kept. A link is made only
from a tar, to a file in the same folder. What is written may not be larger than the list
says.

### Linux package commands

Shown on the setup and Tools pages instead of an Install button when the system package
manager is the right source: for what is missing, not for a copy that is too old. Detection reads `/etc/os-release` (`ID`, `ID_LIKE`)
and leaves out the systems with a read-only root named below.

| Family | Command shown |
|---|---|
| Arch, CachyOS, Manjaro | `sudo pacman -S --needed mpv yt-dlp ffmpeg` |
| Debian, Ubuntu, Mint | `sudo apt install mpv yt-dlp ffmpeg` |
| Fedora | `sudo dnf install mpv yt-dlp ffmpeg` (ffmpeg may need RPM Fusion; the page says so) |
| openSUSE | `sudo zypper install mpv yt-dlp ffmpeg` |
| Other | No command: one sentence that says to install what is missing with the system's software tool, or to choose its file |

On SteamOS the root file system is read-only by default, so the AppImage and managed
downloads are the supported path there; the pacman line is not shown. The same holds for every
system that runs from an image: OSTree ones such as Fedora Silverblue and Bazzite
(`/run/ostree-booted` exists, or `OSTREE_VERSION` is set) and transactional openSUSE
(`opensuse-microos` in `ID` or `ID_LIKE`, or `VARIANT_ID=transactional`).

For mpv, the pages give `flatpak install flathub io.mpv.Mpv` where no player is there and no
package helps: on those systems, and on any system where its own mpv is too old or the
Flatpak is asked for (`players.mpv_flatpak`) and not there.

## Packages

### Linux packages

| Package | Built by | Updated by | Notes |
|---|---|---|---|
| AppImage | `packaging/build-linux.sh`, in the build image | The in-app updater | Carries what playback needs on a desktop: WebKitGTK and an `mpv` executable with their libraries, but for those named below, and libmpv from the in-window player phase on. Downloads still need yt-dlp and ffmpeg (managed). |
| `.deb` | The same | The user (`apt`); the app only announces new versions | Depends: `libwebkit2gtk-4.1-0`, `libgtk-3-0`, `curl`, `libc6 (>= 2.36)`, and `libmpv2` from the in-window player phase on. Recommends: `mpv`, `yt-dlp`, `ffmpeg`, `xdg-utils`. |
| `.rpm` | The same | The user | Requires the libraries of WebKitGTK 4.1 and GTK 3 by their sonames, `curl` and glibc 2.36 (`mpv-libs` with the in-window player). Recommends the same as the `.deb`. |
| AUR `moonreel` | `packaging/aur/moonreel`, from the release tag | AUR helper | depends: `webkit2gtk-4.1 gtk3 mpv curl`; optdepends: `yt-dlp`, `ffmpeg`, `syncplay`, `vlc`; makedepends: `cargo nodejs npm` |
| AUR `moonreel-bin` | `packaging/aur/moonreel-bin`, from the release `.deb` | AUR helper | Same run-time dependencies |

**Building them.** `packaging/build-linux.sh <work folder> [<commit>]` deletes and makes anew
what it keeps in the work folder, so it takes only a new or empty one, or one an earlier run
left its mark in, and none that is in the repository or holds it. It clones the commit, builds
the image of `packaging/Containerfile` with Podman, without root, and leaves the AppImage, the
`.deb`, the `.rpm`, `SHA256SUMS` and `THIRD-PARTY-SOURCES.md` in `<work folder>/out`, after the
checks of `packaging/{appimage,deb,rpm}/verify.sh`. The one of the AppImage refuses a library
that something in it is linked with and that is neither inside nor in
`packaging/appimage/system-libraries.txt`. The AUR packages are built on an Arch
system and checked by `packaging/aur/verify.sh`. `moonreel` is built with `MOONREEL_PUBLISH=1` as the
release is, so it cannot be built from a tree without the project's keys. The upstream script is a `source` entry of the
AUR package, at the commit and checksum of `engine/manifest/bundled.json`
(`scripts/packaging.test.mjs` holds the two together).

**Build image.** Debian 12, so glibc 2.36 is the oldest a package runs on. Ubuntu 22.04 has mpv
0.34.1, below the minimum. Debian 12 has 0.35.1 and its FFmpeg gets security fixes, while the
fixes of Ubuntu 24.04 for FFmpeg and mpv were seen only under Ubuntu Pro. The price (read on
2026-12-27): Debian 12's WebKitGTK has had no security support since April 2026 (DSA-6232-1),
and the AppImage carries it. Its WebView shows only the app's own pages under a strict CSP;
pictures from AniList are the outside input it decodes. Look at the choice again before 1.0.
The other packages use the system's WebKitGTK.

**What the AppImage leaves to the system** is listed in
`packaging/appimage/system-libraries.txt`. The app needs what every desktop has, the C library,
OpenGL, EGL, DRM, ALSA, fontconfig and X11 among them. Its `mpv` needs these too, and does not
start where one is missing: JACK (`libjack.so.0`), PipeWire (`libpipewire-0.3.so.0`), libusb
(`libusb-1.0.so.0`), GMP (`libgmp.so.10`), VA-API (`libva.so.2` with its `drm`, `wayland` and
`x11` libraries) and VDPAU (`libvdpau.so.1`). The last two are left out on purpose: they look
for the video drivers where the distribution that built them has them. The system also needs
`sh`, `sed`, `grep` and `curl`, and FUSE to mount the image (without it,
`APPIMAGE_EXTRACT_AND_RUN=1`).

The tray icon ([G16](17-decisions.md)) speaks the StatusNotifierItem protocol itself
(Tauri's `linux-ksni`), so no package depends on an appindicator library. The Tauri bundler
would add one, and stop a build that lacks its development package, if it saw the tray
feature. It reads Tauri's features in `Cargo.toml`, and reads none from a dependency that is
inherited from the workspace, as this one is (read at CLI 2.13.1; the built packages name
none). A `tauri` dependency written out in `src-tauri/Cargo.toml` would bring it back. A
desktop without a tray, such as GNOME without an extension, shows no icon.

- Bundling `mpv` and its libraries into the AppImage is done at build time from the build
  image's packages with the AppImage tooling Tauri uses; the size cost (tens of MB) is
  accepted for "one file, works on a Steam Deck" (design decision G21).
- The AppImage sets no global state. The `moonreel://` scheme is registered at first run
  ([08](08-metadata-and-trackers.md#sign-in-flow-in-the-app)) by the deep-link plugin's
  `register_all()` ([19](19-stack.md#rust)), which writes a desktop file under
  `~/.local/share/applications/` with `MimeType=x-scheme-handler/moonreel;` pointing at
  the AppImage's current path. It is run again when the path changes. The file's exact
  name is the plugin's (**check**).
- Wayland and X11 are both supported. No `GDK_BACKEND` is forced. Known WebKitGTK
  problems with some GPU drivers are handled by documenting
  `WEBKIT_DISABLE_DMABUF_RENDERER=1` in troubleshooting, not by setting it for everyone.

### Steam Deck

- Install: download the AppImage in Desktop Mode, make it executable, "Add to Steam" as
  a non-Steam game. The README has pictures for these four steps.
- In Gaming Mode the app runs under gamescope at 1280×800, fullscreen, with Steam Input
  presenting a standard gamepad. Controller mode starts automatically
  ([02](02-screens-and-flows.md#controller-mode)). Detection: environment variable
  `SteamDeck=1` or `SteamGamepadUI=1` (**check** in spike S18).
- No Secret Service in Gaming Mode: tokens use the file fallback
  ([07](07-data-and-storage.md#secrets)).
- Browser sign-in for trackers needs a browser, which Gaming Mode lacks. The tracker page
  detects this and says "Connect trackers in Desktop Mode"; Kitsu's form works anywhere.
- Default download folder is on the internal drive; the folder picker can choose an SD
  card.

## Build

| | |
|---|---|
| Toolchain | Rust (pinned in `rust-toolchain.toml`), Node 26 (pinned in `.nvmrc`), npm. Versions: [19](19-stack.md#toolchain) |
| Build packages | Debian family: `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev librsvg2-dev libudev-dev pkg-config`, plus `libmpv-dev` once the in-window player links it. `libssl-dev` from Tauri's usual list is left out: no crate links OpenSSL ([19](19-stack.md#dependencies-and-the-supply-chain)) |
| C code for TLS | `aws-lc-sys` compiles AWS-LC ([19](19-stack.md#rust)); it needs a C compiler (`build-essential`) |
| C code for archives | `liblzma-sys` compiles liblzma with the same C compiler |
| Commands | `npm ci`, `npm run engine:fetch` (downloads the engine pack of the build; without it the app has no engine), `npm run tauri dev`, `npm run tauri build`. Cargo runs with `--locked` |

`aws-lc-sys` needs no CMake, Go or bindgen: the bindings are included (read from the
documentation and the build script of 0.48.0). If `pkg-config` or the
`OPENSSL_*` variables point at an installed AWS-LC, the build links that one instead;
`AWS_LC_SYS_USE_SYSTEM=0` prevents it, and the build image sets it.

Identifiers read at build time ([08](08-metadata-and-trackers.md#client-identifiers)):

| Variable | Needed for | If absent |
|---|---|---|
| `MOONREEL_ANILIST_CLIENT_ID` | Built-in AniList sign-in | The committed default is used |
| `MOONREEL_MAL_CLIENT_ID` | Built-in MyAnimeList sign-in (CI secret) | MyAnimeList offers only "Use my own client ID". This is the case for source builds, including the AUR source package |

Cargo features of `moonreel-desktop`:

| Feature | Default | Effect |
|---|---|---|
| `embedded-player` | on from the phase that ships it | Links libmpv and builds the in-window back end |
| `managed-downloads` | on | Compiles in managed tool installs and the installation of new versions of the app. A packager can switch it off who wants a build that downloads no programs; such a build still says that there is a new version. What the updater actually does is decided at run time by the install kind (below), because the `.deb`, `.rpm` and AppImage carry the same binary. |
| `e2e` | off | For trying and testing the app: a made-up engine pack and a data folder of its own ([15](15-testing.md#end-to-end)). Never in a release |

`embedded-player` arrives with what it switches. The engine pack has no
feature of its own: every build takes what `engine/bundled/` holds
([G12](17-decisions.md)).

CI (public GitHub Actions) builds every package on tags and runs the checks in
[15](15-testing.md#ci); they are built as [above](#linux-packages). The app updater's signing key is a CI secret of a job that builds nothing; the engine
manifest key never touches CI ([12](12-updates.md#keys)).

## Install kinds

The app must know how it was installed, because update behaviour differs.

| Kind | Detected by | Updater | Managed tools |
|---|---|---|---|
| `appimage` | `APPIMAGE` is set and the program lies below `$APPDIR` | in-app, when `$APPDIR` is the mount of that file ([12](12-updates.md#the-app)) | yes |
| `system` (deb, rpm, AUR, source) | None of the above | announce only | Package-manager command shown first; a managed download is the second choice for yt-dlp, ffmpeg and curl-impersonate, and is never offered for mpv |

`APPIMAGE` alone says nothing: a terminal or an editor that is itself an AppImage hands its
variables to everything it starts. The kind is read in `crates/common`
(`install_kind.rs`).

The kind is shown in Settings → About and written into the diagnostics bundle.
