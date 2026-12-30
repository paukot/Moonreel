# 11. Platforms and packaging

Decisions: platforms [D4](17-decisions.md), distribution [D3](17-decisions.md), the mpv of
the AppImage [G21](17-decisions.md), no installed tools [G73](17-decisions.md).

## Support matrix

Moonreel supports Linux on x86-64, with glibc 2.36 or newer, on every distribution
([D4](17-decisions.md)). Nothing in the code is written for another system: the host links
GTK, WebKitGTK and D-Bus without a condition.

| Platform | Shipped as | WebView |
|---|---|---|
| Linux x86-64 | AppImage, portable `.tar.gz`, `.deb`, `.rpm`, AUR | WebKitGTK 4.1: inside the AppImage and the `.tar.gz`, the system's for the packages |
| Steam Deck (SteamOS 3) | The same AppImage | Inside |

The release checklist ([15](15-testing.md#release-checklist)) is run on both, and bugs block a
release. Other systems and architectures are not built or tested.

## What is needed at run time

| Need | Where it comes from |
|---|---|
| libmpv (the player in the window) | The system's `libmpv.so.2` for the packages; inside the AppImage. Every build links it |
| mpv (the player outside it) | The system's package or the Flatpak. Optional |
| VLC, Syncplay | Found only. Optional |
| ffmpeg | The system's, on `PATH`. Optional: without it an episode has no picture of its own |
| Keychain | Secret Service. Optional: without one, tokens go to a file ([07](07-data-and-storage.md#secrets)) |
| FUSE | To mount the AppImage. Without it, `APPIMAGE_EXTRACT_AND_RUN=1` or the `.tar.gz` |

Moonreel installs no program and updates none but itself ([G73](17-decisions.md),
[12](12-updates.md)).

## Tools

How `crates/tools` finds and checks the programs Moonreel starts. It installs none.

### Discovery

Six things are looked for: `mpv`, the Flatpak mpv, the mpv of the AppImage, `vlc`,
`syncplay` and `ffmpeg`. For each, in this order, the first that passes its check wins:

1. The path set by the user in the settings (`players.mpv_path`, `players.vlc_path`,
   `players.syncplay_path`). ffmpeg has no such setting: it is always the one of `PATH`.
2. Every file of that name on `PATH`, in the order of `PATH`.
3. For the mpv of the AppImage only: the path the host names.

There are no other places. `PATH` is the one of the process as it is, and a check runs
with the whole environment of the process, in Moonreel's scratch folder.

**Which mpv.** While `players.mpv_flatpak` is on, only the Flatpak is looked for. Otherwise
`mpv`; where that gives nothing usable, the Flatpak `io.mpv.Mpv`, asked by
`flatpak run io.mpv.Mpv --version`; where that gives nothing, the mpv of the AppImage.

**The mpv of the AppImage is carried and not used by its path.** The image has
`usr/bin/mpv` ([G21](17-decisions.md)), and `crates/tools` can look for it, but the host
names no path for it, so that step never finds one. Whether the image's start script puts
its folder on `PATH`, where step 2 would find it as a program of the system, has not been
tried.

**The check.** `<tool> --version` (ffmpeg: `-version`) with 5 seconds and at most 64 KB of
answer. The program has to end with code 0, and its answer has to start with its own name,
in any case: a file chosen by hand may be another program that answers with a number. The
version is the first word of the first line that reads as `major.minor` or
`major.minor.patch`, after a leading `v` or `n`. Syncplay is not asked, as asking it can
open its window: it counts as found when it is on `PATH` or the chosen file can be run.

- A copy that fails to run is passed over.
- One that runs but names no version, such as a development build of mpv, is accepted
  with an unknown version.
- When only copies below the minimum exist, the first of them is reported as too old.

| Tool | Minimum | Why |
|---|---|---|
| mpv, in all three forms | 0.35 | The control socket as [05](05-player.md#protocol) uses it. [S4](appendix-b-open-spikes.md#s4-mpv-control-socket) passed on 0.34.1 to 0.42; nothing older was tried |
| libmpv | `libmpv.so.2` | Not discovered: it is the library the app was linked with. It is tried once, and the answer is kept |
| VLC | None | |
| ffmpeg | 5.0 | Kept from the time it muxed downloads. The thumbnails do not look at it: they start `ffmpeg` by its name on `PATH`, with 15 seconds for a picture ([03](03-architecture.md#images)) |

An answer is kept for the session. It is asked again when the setup shows its tools, when
a path in the settings changes, when the file that was found is gone, and for one player
after it failed to start. Nothing is looked for at the start of the app.

A file chosen by hand is checked the same way. One that is not the tool is refused with
`setup.path_invalid`, one below the minimum with `setup.version_too_old`
([10](10-errors-and-recovery.md#catalogue)).

### Linux package commands

Shown by the tools step of the setup for what is missing. The family is read from
`/etc/os-release` (`ID`, then each word of `ID_LIKE`).

| Names | Command shown |
|---|---|
| `arch`, `cachyos`, `manjaro` | `sudo pacman -S --needed mpv ffmpeg` |
| `debian`, `ubuntu`, `linuxmint` | `sudo apt install mpv ffmpeg` |
| `fedora` | `sudo dnf install mpv ffmpeg` |
| `opensuse`, `opensuse-leap`, `opensuse-tumbleweed`, `suse` | `sudo zypper install mpv ffmpeg` |
| Anything else | None |

No command is shown on a system that runs from an image, whose packages cannot be
installed this way: `/run/ostree-booted` exists, `OSTREE_VERSION` is set,
`VARIANT_ID=transactional`, or a name is `steamos` or `opensuse-microos`.

The step gives `flatpak install flathub io.mpv.Mpv` where there is no player at all, mpv
was not found, and one of these holds: the system runs from an image, its own mpv is too
old, or the Flatpak is asked for (`players.mpv_flatpak`).

## Packages

### Linux packages

| Package | Built by | Updated by | Depends on |
|---|---|---|---|
| AppImage | `packaging/build-linux.sh`, in the build image | Itself ([12](12-updates.md#the-app)), or `install.sh` | Carries WebKitGTK, libmpv and an `mpv` executable with their libraries, but for those named below |
| `.tar.gz` | The same: the AppImage, unpacked and packed again | `install.sh` | As the AppImage, without FUSE |
| `.deb` | The same | The user (`apt`); the app only announces a new version | `libc6 (>= 2.36)`, `libwebkit2gtk-4.1-0`, `libgtk-3-0`, `libmpv2`. Recommends `mpv`, `xdg-utils` |
| `.rpm` | The same | The user | glibc 2.36 and the libraries of WebKitGTK 4.1, GTK 3 and libmpv by their sonames. Recommends `mpv`, `xdg-utils` |
| AUR `moonreel` | `packaging/aur/moonreel`, from the release tag | An AUR helper | `webkit2gtk-4.1 gtk3 mpv`; optional `syncplay`, `vlc`; to build: `cargo nodejs npm` |
| AUR `moonreel-bin` | `packaging/aur/moonreel-bin`, from the release `.deb` | An AUR helper | The same |

**`install.sh`**, at the root of the repository, installs, updates and removes a release
for one user. It takes only Linux on x86-64 and needs `curl` and `sha256sum`.

| Format | Chosen by itself when | What it does |
|---|---|---|
| `pacman` | `pacman` and `makepkg` are there, the system is of the Arch family and not SteamOS, and it does not run as root | Makes a `moonreel-bin` package of the release `.deb` and installs it with `makepkg -si` |
| `appimage` | Else, when `/dev/fuse` exists | `~/.local/share/moonreel/Moonreel.AppImage`, a link `~/.local/bin/moonreel`, a desktop file and an icon |
| `tar.gz` | Else | Unpacks to `~/.local/share/moonreel/app` and links its `AppRun` |

It takes the newest release that is not a draft, checks the file against the `SHA256SUMS`
of that release, and checks no signature. `--format`, `--version` and `--uninstall` choose
otherwise. Removing leaves Moonreel's data where it is.

**Building them.** `packaging/build-linux.sh <work folder> [<commit>]` deletes and makes anew
what it keeps in the work folder, so it takes only a new or empty one, or one an earlier run
left its mark in, and none that is in the repository or holds it. It clones the commit, builds
the image of `packaging/Containerfile` with Podman, without root, and leaves the AppImage, the
`.tar.gz`, the `.deb`, the `.rpm`, `SHA256SUMS` and `THIRD-PARTY-SOURCES.md` in
`<work folder>/out`, after the checks of `packaging/{appimage,deb,rpm}/verify.sh`. The one of
the AppImage refuses a library that something in it is linked with and that is neither inside
nor in `packaging/appimage/system-libraries.txt`. Every package is refused whose program
holds the name of a test switch, or asks for a newer glibc than 2.36.

The AUR packages are built by hand on an Arch system; no workflow builds or publishes them.
`packaging/aur/verify.sh` is meant to check a built one and does not run as it stands: it
calls a check that no longer exists, and asks for a dependency on `curl` that neither
package has.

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
for the video drivers where the distribution that built them has them
([S19](appendix-b-open-spikes.md#s19-mpv-inside-the-appimage)).

- The `mpv` of the image is the build image's package, put in by the AppImage tooling that
  Tauri uses. The size it costs is accepted for one file that is enough on a Steam Deck
  ([G21](17-decisions.md)).
- Wayland and X11 are both supported. No `GDK_BACKEND` is forced.
- There is no tray icon. `src-tauri/Cargo.toml` still asks Tauri for its tray features,
  which nothing uses.

### Desktop files and links

| Where | Written by | `Exec` | `MimeType` |
|---|---|---|---|
| `.deb`, `.rpm`, AppImage | Tauri's bundler, by its own template. The scheme comes from `plugins.deep-link.desktop.schemes` in `tauri.conf.json` | `moonreel %U` | `x-scheme-handler/moonreel` |
| AUR `moonreel` | `packaging/aur/moonreel.desktop` | `moonreel %U` | `x-scheme-handler/moonreel` |
| `install.sh`, for the AppImage and the `.tar.gz` | The script | `~/.local/bin/moonreel %U` | `x-scheme-handler/moonreel` |
| An AppImage that runs without `install.sh` | Moonreel, when a sign-in to AniList begins: `~/.local/share/applications/dev.moonreel.client.links.desktop`, which no menu shows, and `xdg-mime default` | The image's own path and `%u` | `x-scheme-handler/moonreel` |

A link `moonreel://auth/…` reaches the app as an argument, of the first start or of a second one,
which hands it on ([08](08-metadata-and-trackers.md#sign-in-flow-in-the-app)). The deep-link
plugin of Tauri is not used: its command line tool reads the setting without it, and the plugin
would add only what the single-instance plugin does already ([G98](17-decisions.md)). An AppImage
writes its entry only when it is needed: an image that is only tried out leaves nothing behind.
`install.sh --uninstall` removes that entry too. No link has been opened by a real browser yet
([S16](appendix-b-open-spikes.md#s16-deep-links-and-single-instance)).

### Steam Deck

- Install: the AppImage, by `install.sh` or by hand in Desktop Mode, then "Add to Steam"
  as a non-Steam game.
- Gaming Mode is known by the environment: `SteamDeck=1` or `SteamGamepadUI=1`. Controller
  mode then starts by itself while `ui.controller_mode` is `auto`
  ([02](02-screens-and-flows.md#controller-mode)). What Steam Input, gamescope and the
  window do there has not been tried on a device
  ([S18](appendix-b-open-spikes.md#s18-steam-deck-input)).
- A tracker sign-in needs a browser, which Gaming Mode lacks. Nothing in the app says so:
  sign in from Desktop Mode.
- Where there is no Secret Service, tokens go to the file
  ([07](07-data-and-storage.md#secrets),
  [S15](appendix-b-open-spikes.md#s15-keychain-on-steam-deck)).

## Build

| | |
|---|---|
| Toolchain | Rust (pinned in `rust-toolchain.toml`), Node 26 (pinned in `.nvmrc`), npm. Versions: [19](19-stack.md#toolchain) |
| Build packages | Debian family: `libwebkit2gtk-4.1-dev libmpv-dev build-essential curl wget file libxdo-dev librsvg2-dev libudev-dev pkg-config`. `libssl-dev` from Tauri's usual list is left out: no crate links OpenSSL ([19](19-stack.md#dependencies-and-the-supply-chain)) |
| C code for TLS | `aws-lc-sys` compiles AWS-LC ([19](19-stack.md#rust)); it needs a C compiler (`build-essential`) |
| Commands | `npm ci`, `npm run tauri dev`, `npm run tauri build`. Cargo runs with `--locked` |

`aws-lc-sys` needs no CMake, Go or bindgen: the bindings are included (read from the
documentation and the build script of 0.48.0). If `pkg-config` or the
`OPENSSL_*` variables point at an installed AWS-LC, the build links that one instead;
`AWS_LC_SYS_USE_SYSTEM=0` prevents it, and the build image sets it.

Read at build time:

| Variable | Effect | If absent |
|---|---|---|
| `MOONREEL_MAL_CLIENT_ID` | Moonreel's client ID at MyAnimeList, compiled in ([08](08-metadata-and-trackers.md#client-identifiers)). The release workflow passes it from the secret of the same name | None is compiled in, and every user enters an ID. So it is with the AUR package `moonreel`, which is built by its user |
| `MOONREEL_PUBLISH=1` | Marks the build as a published one: About links to the release of its version | About shows the version without a link |

The updater's key is not a variable: it is `plugins.updater.pubkey` in
`src-tauri/tauri.conf.json`, and it is empty in the repository ([12](12-updates.md#keys)).

Cargo features of `moonreel-desktop`:

| Feature | Default | Effect |
|---|---|---|
| `managed-downloads` | on | Compiles in what lets an AppImage install a new version of itself (the updater plugin). The name is from an earlier time: no build downloads anything else. A packager whose rules forbid that builds with `--no-default-features`; such a build still says that there is a new version. What the updater does is decided at run time by the install kind (below), because the `.deb`, the `.rpm` and the AppImage carry the same program |
| `e2e` | off | For trying and testing the app: a data folder of its own, other addresses for AniList, MyAnimeList and updates, and an answer for the folder dialog ([15](15-testing.md#end-to-end)). Never in a release; the checks of the packages refuse it |

The player in the window has no feature: every build links libmpv.

Packages are built by the workflow `release.yml`, on a push to `main`, on a tag `v…` and by
hand, as [above](#linux-packages) ([12](12-updates.md#releasing-the-app)). The workflow
`ci.yml` builds none and holds no key; what it runs is in [15](15-testing.md#ci).

## Install kinds

The app must know how it was installed, because updates differ.

| Kind | Detected by | A new version |
|---|---|---|
| `appimage` | `APPIMAGE` and `APPDIR` are set and the program lies below `$APPDIR` | Installed by the app when `$APPDIR` is the FUSE mount of that file ([12](12-updates.md#the-app)); else announced |
| `system` (`.deb`, `.rpm`, AUR, source) | None of the above | Announced only |

`APPIMAGE` alone says nothing: a terminal or an editor that is itself an AppImage hands its
variables to everything it starts. The kind is read in `crates/common`
(`install_kind.rs`). Which kind the unpacked `.tar.gz` reports has not been tried; it
cannot replace itself either way.

The kind is shown in Settings → About and written into the diagnostics bundle.
