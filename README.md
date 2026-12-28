# Moonreel

A local-first desktop anime library and player wrapper for Linux: point it at your downloaded
anime folders, let it recognize seasons, movies, OVAs and extras read-only, fetch rich metadata
from AniList, and watch in the built-in `libmpv` player or with external `mpv`, VLC, Syncplay
or a custom player.

> **Alpha (`v0.1.0`).** Built for Linux x86-64 (desktop and Steam Deck). Packages (AppImage,
> `.deb`, `.rpm`, and AUR) are produced from release tags; you can also build from source below.

## What it does

- **Local library scanner (strictly read-only).** Point Moonreel at one or more folders (such
  as your Downloads or Anime directory). It recognizes TV seasons, multi-cour splits,
  multi-season packs, standalone movies, OVAs, specials and `Extras/` without ever renaming,
  moving or modifying your files. Unmatched folders can be reviewed and matched manually.
- **Built-in `libmpv` player.** Watch directly inside Moonreel with a theater layout, corner
  mini-player, per-episode video frame previews (via `ffmpeg`), AniSkip intro/outro skipping,
  auto-next countdown, and a right-click context menu with audio/subtitle tracks, chapters,
  speed, sync delays, aspect ratio, zoom, rotation, deinterlace, hardware decoding,
  screenshots (`~/Pictures/Moonreel`) and a `Shift+I` media info HUD.
- **External player integrations.** Prefer an external player? Launch local episodes in `mpv`
  (with full IPC progress tracking, exact resume, range play and OS media keys), VLC, Syncplay
  or a custom command.
- **AniList overview & Discover.** Browse the AniList Discover catalog with instant **"On disk"**
  badges for shows in your local library. Each show opens in an AniList-style overview with a
  banner, metadata sidebar, visual Relations cards, and local episode previews.
- **Optional tracker sync.** Keep watch progress and watchlists in sync with AniList or
  MyAnimeList via OAuth, or stay 100% offline with local SQLite storage—no account required,
  no analytics, no crash reports.
- **Controller & Steam Deck ready.** Built-in gamepad support (`gilrs`), spatial navigation,
  on-screen keyboard, button hint bar, and Steam Deck Gaming Mode detection, plus responsive
  scaling for 2K and larger displays.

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

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE).

## Working on Moonreel

The design documents, in reading order, are listed in [docs/README.md](docs/README.md).
The rules for changes are in [AGENTS.md](AGENTS.md).
