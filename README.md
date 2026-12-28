# Moonreel

A local-first desktop anime library and player wrapper: point it at your downloaded anime
folders, let it recognize seasons, movies, OVAs and extras automatically, fetch rich
metadata from AniList, and play in `mpv`, VLC, Syncplay or a custom player.

> **Early.** There are no releases yet, so you build it yourself. It runs on Linux x86-64.

## What it does

- **Local library scanner (strictly read-only).** Point Moonreel at one or more folders
  (such as your Downloads or Anime directory). It recognizes TV seasons, multi-cour
  splits, multi-season packs, standalone movies, OVAs, specials and `Extras/` without ever
  renaming, moving or modifying your files.
- **Rich AniList metadata.** Automatically fetches posters, wide banners, synopses,
  scores, genres, studios, airing schedules and franchise relations from AniList's public
  API, plus MAL IDs for AniSkip.
- **Discovery with local availability.** Browse Trending, Top Airing, Most Popular,
  Upcoming and filtered Discover catalogs—every show immediately shows whether you already
  have it downloaded locally.
- **Player integrations.** Plays in external `mpv` (with IPC progress tracking, exact
  resume, AniSkip intro/outro skipping, auto-next countdown, episode range queues and OS
  media keys), plus VLC, Syncplay or a custom command. An in-window `libmpv` player is
  planned for a later phase.
- **Local history and watchlist.** Tracks watch progress, history and watchlist locally in
  SQLite. No account required, no analytics, no crash reports.

## What you need

- Linux on x86-64 (glibc 2.36 or newer).
- WebKitGTK 4.1 (or the AppImage, which bundles it).
- `mpv` 0.35 or newer for full player control (VLC, Syncplay or custom commands also work
  as launch-only players).

## Build from source

Needs [Rust through rustup](https://rustup.rs), Node 26, and the Linux build packages
listed in [docs/11-platforms-and-packaging.md](docs/11-platforms-and-packaging.md#build).

```sh
npm ci
npm run tauri dev          # development app with hot reload
npm run dev:mock           # frontend in a browser with mock IPC
npm run tauri build -- --no-bundle
```

## Your data

Moonreel keeps its SQLite database and settings in `~/.local/share/dev.moonreel.client/`
and cached artwork in `~/.cache/dev.moonreel.client/`. Your media folders are read-only:
deleting the app or resetting Moonreel's data never touches your video files.

## Disclaimer

Moonreel is a local media library and player wrapper. It does not include any streaming
scrapers, downloaders or third-party video sources; you bring your own files. Moonreel is
not affiliated with AniList, MyAnimeList, Kitsu or any studio. Free software under the
GPL-3.0-or-later, provided without warranty.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE).

## Working on Moonreel

The design documents, in reading order, are listed in [docs/README.md](docs/README.md).
The rules for changes are in [AGENTS.md](AGENTS.md).
