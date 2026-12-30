# Moonreel

A local-first desktop anime library and player wrapper for Linux: point it at your downloaded
anime folders, let it recognize seasons, movies, OVAs and extras read-only, fetch rich metadata
from AniList, and watch in the built-in `libmpv` player or with external `mpv`, VLC, Syncplay
or a custom player.

> **Alpha (`v0.1.0`).** Built for Linux x86-64 (desktop and Steam Deck). An `AppImage`, a
> portable `.tar.gz`, a `.deb` and an `.rpm` are attached to GitHub Releases. These and
> `install.sh` are the only official channels.

## Install & Update

Run this one-line installer on Linux x86-64 (re-run the same command anytime to update):

```sh
curl -fsSL https://raw.githubusercontent.com/paukot/Moonreel/main/install.sh | bash
```

- **Arch Linux & Arch-based distros:** Automatically downloads the verified release, builds a
  native `moonreel-bin` package, and installs it via **`pacman`** (so dependencies like
  `webkit2gtk-4.1`, `gtk3`, and `mpv` are tracked and it uninstalls cleanly with `pacman`).
- **Other Linux distros & Steam Deck:** Downloads and verifies the **AppImage** (or portable
  **`.tar.gz`** if FUSE is unavailable), installs to `~/.local/share/moonreel`, links
  `~/.local/bin/moonreel`, and adds a desktop launcher.

You can also pick a specific format or version:

```sh
# Portable .tar.gz archive (no FUSE required)
curl -fsSL https://raw.githubusercontent.com/paukot/Moonreel/main/install.sh | bash -s -- --format tar.gz

# AppImage directly (even on Arch)
curl -fsSL https://raw.githubusercontent.com/paukot/Moonreel/main/install.sh | bash -s -- --format appimage

# Pin a specific release tag
curl -fsSL https://raw.githubusercontent.com/paukot/Moonreel/main/install.sh | bash -s -- --version v0.1.0
```

Manual downloads (`.AppImage`, `.tar.gz`, `.deb`, `.rpm`, and `SHA256SUMS`) are also available on
the [GitHub Releases](https://github.com/paukot/Moonreel/releases) page.

### Uninstall

- **Arch Linux (`pacman`):**
  ```sh
  sudo pacman -R moonreel-bin
  ```
- **Any Linux distro (removes either `pacman` or `~/.local` install):**
  ```sh
  curl -fsSL https://raw.githubusercontent.com/paukot/Moonreel/main/install.sh | bash -s -- --uninstall
  ```

Uninstalling never deletes your anime folders or your local library database in
`~/.local/share/dev.moonreel.client/`.

## What it does

- **Local library scanner (strictly read-only).** Point Moonreel at one or more folders (such
  as your Downloads or Anime directory). It recognizes TV seasons, multi-cour splits,
  multi-season packs, standalone movies, OVAs, specials and `Extras/` without ever renaming,
  moving or modifying your files. Unmatched folders can be reviewed and matched manually.
- **Built-in `libmpv` player.** Watch directly inside Moonreel with a theater layout, corner
  mini-player, per-episode video frame previews (via `ffmpeg`), AniSkip intro/outro skipping,
  the next episode offered at the end, a queue, a sleep timer, tracks remembered for each show, and
  a right-click context menu with audio/subtitle tracks, chapters,
  speed, sync delays, aspect ratio, zoom, rotation, deinterlace, hardware decoding,
  screenshots (`~/Pictures/Moonreel`) and a `Shift+I` media info HUD.
- **External player integrations.** Prefer an external player? Launch local episodes in `mpv`
  (with full IPC progress tracking, exact resume, range play and OS media keys), VLC, Syncplay
  or a custom command.
- **Home and My List.** Home starts with what you are watching, followed by rows you can choose
  and arrange: what is next on your disk, what airs today, shows like those you watched. My List
  keeps status, score, dates, rewatches, notes and collections of your own. Statistics are
  counted on your computer from your own history.
- **Browse & search.** Browse the AniList catalog by genre, tag, season, score and more, with
  **"On disk"** badges for shows in your local library, a week's schedule, and search from
  anywhere with `Ctrl+K`. Each show has a page with its episodes, similar and related shows,
  details, cast and staff, and reviews; studios and people have pages too.
- **Optional AniList and MyAnimeList accounts.** Keep your list in sync with one or both, in both
  directions and with every field, or stay 100% offline with local SQLite storage—no account
  required, no analytics, no crash reports. An AniList account adds your profile, favourites,
  recommendations, notifications and what the people you follow are watching. Signing in happens in your browser, and nothing is synced before
  you have seen what would change. It needs a client ID that you register with the service
  yourself: none is built in yet.
- **Controller & Steam Deck ready.** Built-in gamepad support (`gilrs`), spatial navigation,
  on-screen keyboard, button hint bar, and Steam Deck Gaming Mode detection, plus responsive
  scaling for 2K and larger displays. Not yet tried on a Steam Deck itself.

## What you need

- Linux on x86-64 (glibc 2.36 or newer).
- WebKitGTK 4.1 and GTK 3 (bundled in the AppImage).
- `libmpv` (`libmpv2`) for the built-in player.
- Optional: `ffmpeg` for generating per-episode video frame thumbnails; `mpv` 0.35+, VLC, or
  Syncplay if you prefer external players.

## Build from source

Needs [Rust through rustup](https://rustup.rs), Node 26, and the Linux build packages listed in
[docs/11-platforms-and-packaging.md](docs/11-platforms-and-packaging.md#build) (including
`libmpv-dev`).

```sh
npm ci
npm run tauri dev          # development app with hot reload
npm run dev:mock           # frontend in a browser with mock IPC
npm run tauri build -- --no-bundle
```

## Your data

Moonreel keeps its SQLite database and settings in `~/.local/share/dev.moonreel.client/` and
cached artwork and episode thumbnails in `~/.cache/dev.moonreel.client/`. Your media folders
are strictly read-only: deleting the app or resetting Moonreel's data never touches your video
files.

## Disclaimer

Moonreel is a local media library and player wrapper. It does not include any streaming
scrapers, downloaders or third-party video sources; you bring your own files. Moonreel is not
affiliated with AniList, MyAnimeList, Kitsu or any studio. Free software under the
GPL-3.0-or-later, provided without warranty.

The legal position, what Moonreel contacts and the terms of the services it uses are in
[docs/13-legal-and-distribution.md](docs/13-legal-and-distribution.md).

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE).

## Working on Moonreel

The design documents, in reading order, are listed in [docs/README.md](docs/README.md).
The rules for changes are in [AGENTS.md](AGENTS.md).
