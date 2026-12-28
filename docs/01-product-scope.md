# 1. Product scope

## What Moonreel is

Moonreel is a free, local-first desktop anime library and player wrapper for Linux and the
Steam Deck. Users bring their own downloaded anime files—seasons, multi-cour splits,
multi-season packs, standalone movies, OVAs and extras—and Moonreel turns those folders
into a rich, poster-forward anime library powered by AniList metadata and seamless player
integrations (`mpv`, VLC, Syncplay, or a custom command).

It has no streaming scrapers, no `ani-cli` integration, no built-in downloader, no account
system of its own, no telemetry and no monetisation.

## Goals

1. **Effortless local recognition.** Point Moonreel at an existing downloads or anime
   folder—no matter how messy the release-group names, nested multi-season packs or loose
   movie `.mkv` files are—and it recognizes them automatically without ever renaming or
   moving a single file.
2. **Rich discovery + local availability.** Browse Trending, Top Airing, Most Popular,
   Upcoming, Airing Schedule and filtered Discover catalogs from AniList, with instant
   badges showing what is already available on disk and ready to play.
3. **First-class playback.** External `mpv` with JSON IPC (exact resume, watch progress,
   AniSkip intro/outro skipping, auto-next countdown, episode range queues, OS media
   keys), plus VLC, Syncplay and custom player commands. Embedded `libmpv` arrives in a
   later phase.
4. **Miruro-inspired ergonomics in Moonlit clothing.** A clean, dark, cinema-first layout
   with a Spotlight Hero, dedicated subsites (Home, My Library, Discover, Schedule,
   Watchlist, History), and a franchise/season switcher on every show page—styled with
   Moonreel's Moonlit palette and tokens.
5. **Usable with a keyboard and controller.** Every screen works with mouse, keyboard and
   gamepad (1280×800 Steam Deck ready).
6. **Translatable.** No user-visible string is hard-coded.

## Non-goals

| Non-goal | Reason |
| --- | --- |
| Streaming scrapers, `ani-cli` or video downloading | Users bring their own files ([D8](17-decisions.md), [D10](17-decisions.md)). |
| Renaming, moving or reorganizing user video files | Media folders are strictly read-only so torrent seeding and personal layouts stay untouched ([G70](17-decisions.md)). |
| Android, iOS, Ubuntu Touch, Windows, macOS | Linux x86-64 and Steam Deck only ([D4](17-decisions.md)). |
| A watch-together protocol of its own | Syncplay is launched instead ([G5](17-decisions.md)). |
| Local-network media server (DLNA / Jellyfin / Plex server) | Desktop client for local/mounted storage, not a server. |
| Multiple profiles, parental controls | One profile per install ([G20](17-decisions.md)). |
| Accounts, cloud sync of Moonreel's own data | Local SQLite + JSON export/import; optional tracker OAuth sync later. |
| Manga, light novels, music | Anime only. |
| Store listings, code signing, sponsorship | [D3](17-decisions.md). |

## Anti-goals

- **Modifying user media folders.** Moonreel never writes sidecar files, `.nfo` files,
  renamed copies or deletions into library roots unless the user explicitly asks to delete
  a file.
- **Silent network behaviour.** Every contacted host is listed in
  [13-legal-and-distribution.md](13-legal-and-distribution.md#network-endpoints) and in
  Settings → Privacy.
- **Breaking offline.** Once scanned, the entire local library, cached artwork, watch
  progress, history and playback work with zero internet connection.

## Feature list

### Home & Discovery (Miruro-inspired)

| ID | Feature |
| --- | --- |
| F-HOME-1 | Full-bleed Spotlight Hero (featured continue-watching or top trending/airing show with banner, badges, synopsis, Play/Details CTA, and spotlight switcher) |
| F-HOME-2 | Continue Watching rail (local progress, one-click resume) |
| F-HOME-3 | In Your Library (Recently Added) rail |
| F-HOME-4 | Trending Now, Top Airing, Most Popular and Upcoming rails from AniList, each showing Local Availability badges |
| F-DISC-1 | Discover / Catalog screen: instant AniList search + filters (Genre, Year, Season, Format, Status, Sort) with Local Availability badges on every card |
| F-DISC-2 | Schedule screen: weekly airing calendar highlighting shows in your library or watchlist |

### Local Library

| ID | Feature |
| --- | --- |
| F-LOC-1 | Configure multiple read-only library root folders (picked via OS dialog) |
| F-LOC-2 | Background recursive scanner with incremental `(path, size, mtime)` fingerprinting and live progress |
| F-LOC-3 | Smart anime filename & folder parser (release groups, `S01E01`, `13.5`, `Part 2`, multi-season packs, standalone movies, alternate cuts, `Extras/`, sidecar subtitles) |
| F-LOC-4 | Franchise- and relation-aware AniList auto-matching with confidence tiers |
| F-LOC-5 | My Library screen: filter by Format (All, TV, Movies, OVA/Specials), Watch Status, or Unmatched; sort by Recently Added, Title, Score, Year; search within library |
| F-LOC-6 | Unmatched / Check Match review workflow: one-click AniList re-match or direct unlinked playback |

### Show Page

| ID | Feature |
| --- | --- |
| F-SHOW-1 | Cinematic banner header, poster, titles (EN/Romaji/Native), synopsis, format, year, status, genres, score, episode count, next airing time |
| F-SHOW-2 | Franchise / Seasons switcher built from AniList relations, showing which seasons, parts, movies and OVAs are already on disk |
| F-SHOW-3 | Episodes list/grid with Local File badges (resolution, Dual Audio, codec, release group), variant picker for alternate cuts, watched/resume progress, Play / Play with…, and Reveal in Folder |
| F-SHOW-4 | Extras / Specials tab surfacing detected `Extras/` and bonus files |
| F-SHOW-5 | "Fix match" manual re-match for any linked local folder/file |

### Playback

| ID | Feature |
| --- | --- |
| F-PLAY-1 | Play in external `mpv` with full JSON IPC control |
| F-PLAY-2 | Play in VLC, Syncplay or a custom command (launch-only) |
| F-PLAY-3 | Resume at the exact second; resume prompt |
| F-PLAY-4 | Next, previous, replay, pick episode, auto-play next with countdown |
| F-PLAY-5 | Skip intro, outro and recap (AniSkip via `mal_id`), manual or automatic |
| F-PLAY-6 | Subtitles on/off, sidecar subtitle loading, subtitle size/delay, audio delay, speed, volume |
| F-PLAY-7 | Now-playing bar with remote controls (external `mpv`) |
| F-PLAY-8 | OS media keys and now-playing metadata (MPRIS) |
| F-PLAY-9 | Play a range of local episodes back to back |
| F-PLAY-10 | In-window `libmpv` player and mini-player (later phase) |

### Watchlist, History & Tracking

| ID | Feature |
| --- | --- |
| F-LIB-1 | Local watchlist with statuses: Watching, Planning, Completed, Paused, Dropped |
| F-LIB-2 | Score (0–10 in half steps), start and finish dates, private notes |
| F-LIB-3 | History view: per-day list of what was watched, clearable |
| F-LIB-4 | Export and import of Moonreel's library/progress as JSON |
| F-TRK-1 | Optional AniList, MyAnimeList and Kitsu two-way OAuth sync (follow-up phase) |

### Everywhere

| ID | Feature |
| --- | --- |
| F-UI-1 | Dark Moonlit theme (default) and light theme |
| F-UI-2 | Full keyboard operation |
| F-UI-3 | Controller mode: spatial navigation, larger targets, on-screen hints |
| F-UI-4 | All strings translatable; language switch without restart |
| F-UI-5 | Diagnostics export and log viewer |
