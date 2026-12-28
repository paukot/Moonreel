# 16. Roadmap

Updated on 2026-12-28 for the pivot to a local-first anime library and player wrapper.

```
P1 Pivot & Prune ─► P2 crates/library ─► P3 Catalog & IPC ─► P4 Miruro-Inspired UI ─► P5 Verification & Polish
                                                                                              │
                    P8 Controller & Steam Deck ◄── P7 Tracker OAuth Sync ◄── P6 In-Window libmpv
```

## P1. Pivot Documentation, Workspace Pruning & Player Decoupling

- Update `docs/`, `AGENTS.md`, `README.md`, `DESIGN.md` and `docs/17-decisions.md`.
- Remove `crates/engine`, `crates/downloads`, `engine/`, and engine/download scripts.
- Trim `crates/tools` (player binary discovery only) and `crates/updates` (app updates only).
- Decouple `crates/player` from `moonreel_engine` so `PlaybackRequest` plays directly
  from `local_files` while preserving `mpv` IPC, AniSkip, resume, auto-next, range play,
  MPRIS, VLC, Syncplay and custom commands.

## P2. `crates/library` & Local Storage Schema

- Add SQLite migration `0010_local_library.sql` (`library_roots`, `local_groups`,
  `local_files`, dropping obsolete engine/download tables).
- Build `crates/library`:
  - `parser.rs` with unit + property tests covering single seasons, multi-cour `Part 2`,
    multi-season packs, combined franchise folders, alternate cuts (`- color`), decimal
    episodes (`13.5`), dot/underscore naming, standalone root movies, `Extras/`, and
    sidecar subtitles.
  - `scanner.rs` read-only recursive walker with incremental `(path, size, mtime)`
    fingerprinting and progress reporting.
  - `matcher.rs` batch AniList lookup + `relations` traversal for seasons/parts/movies/OVAs
    with confidence tiers and manual override persistence.

## P3. Expanded AniList Catalog & Typed Tauri IPC

- Extend `crates/catalog` with Spotlight, Top Airing, Most Popular, Upcoming, filtered
  Discover search, weekly Schedule, and `local_availability` overlays from SQLite.
- Wire `src-tauri` commands & events (`library_roots_*`, `library_scan`,
  `library_local_shows`, `library_unmatched_list`, `library_group_match`,
  `library_file_reveal`, `catalog_discover`, `catalog_schedule`).
- Regenerate `ts-rs` bindings, command/event lists, and `src/api/mocks/` fixtures.

## P4. Miruro-Inspired UI Redesign (Moonlit Palette)

- Update navigation subsites: **Home** (Spotlight Hero + rails), **My Library** (local
  grid, filters, scan progress, Unmatched review), **Discover** (instant search + filters
  + local badges), **Schedule**, **Watchlist**, **History**, **Settings** (Library Folders
  + Players + Playback + General + Privacy + About + Reset).
- Redesign **Show Page**: cinematic banner header, **Franchise / Seasons** relation bar
  with local indicators, **Episodes** list with local file tags (resolution, codec, Dual
  Audio, variant picker, Play / Play with…, Reveal in Folder), and **Extras** tab.

## P5. Verification & Linux Packaging

- Full automated suite (`cargo clippy`, `cargo nextest`, `oxlint`, `tsc`, `vitest`,
  `i18n:check`, `design:lint`, `cargo deny`, `licenses:check`).
- Real-world scan and `mpv`/VLC playback verification against large multi-season & movie
  collections.

## P6. In-Window `libmpv` Player (Later)

- Embedded `libmpv` rendering with Moonlit overlay controls and mini-player.

## P7. Optional Tracker OAuth Sync (Later)

- Two-way sync with AniList, MyAnimeList and Kitsu behind a unified `Tracker` trait.

## P8. Controller Polish & Steam Deck Packaging (Later)

- Full gamepad spatial navigation, on-screen keyboard, and AppImage packaging.
