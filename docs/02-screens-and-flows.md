# 2. Screens and flows

Updated on 2026-12-28 for the local-first anime library pivot and Miruro-inspired layout
(styled with the Moonlit palette in [`DESIGN.md`](../DESIGN.md)).

## Navigation shell & subsites

Moonreel uses two floating pill bars over the content at the top ([G66](17-decisions.md)):
- **Left bar (subsites):** `Home`, `My Library`, `Discover`, `Schedule`, `Watchlist`, `History`
- **Right bar (utilities):** Global instant search field, active scan indicator (when scanning), and `Settings` icon button.

A persistent **Now-Playing Bar** docks at the bottom while external `mpv` is active.

## Screens

### 1. Home (`/`)

Miruro-inspired editorial landing screen combining what is ready to play locally with
AniList discovery:

1. **Spotlight Hero (full-bleed banner)**:
   - Displays a curated spotlight set (prioritizing the user's active Continue Watching show
     if it has a local file ready, followed by top Trending / Airing shows with high-res
     `bannerImage`).
   - Shows title, format/year/score/episode count badges, **On Disk** badge (if locally
     available), 2–3 line synopsis, primary CTA (**Continue Ep N** / **Play** when on disk,
     or **View Details** when not owned), and manual previous/next spotlight controls
     (no auto-advancing timer, [G69](17-decisions.md)).
2. **Continue Watching rail** (wide cards): Local shows with saved progress, showing
   episode number, remaining time, progress bar and one-click resume.
3. **In Your Library (Recently Added) rail**: Newly scanned local shows and movies.
4. **Trending Now rail**: AniList trending, each poster card displaying a subtle **Local**
   availability badge (e.g. `12 eps` or `Movie`) when present in `local_files`.
5. **Top Airing rail**: Current season shows from AniList with local badges.
6. **Most Popular rail**: All-time popular anime from AniList with local badges.

### 2. My Library (`/library`)

The user's local collection—works 100% offline once scanned:

- **Header bar**: Filter tabs (`All`, `TV`, `Movies`, `OVA / Specials`, `Unmatched (N)`),
  watch-status filter, sort menu (`Recently Added`, `Title A–Z`, `Score`, `Year`),
  in-library search input, and a **Scan Folders** button (with live scan progress banner).
- **Empty state (no folders configured)**: Direct CTA to add a media folder (opens OS
  folder picker).
- **Grid**: Virtualized poster grid (`@tanstack/react-virtual`). Each card shows cover
  art, title, local episode coverage (`12 / 12` or `Movie`), and watch progress bar.
- **Unmatched tab**: Lists local folders/files whose AniList match is `unmatched` or
  `needs_review`. Each item shows the folder/file name, episode count, **Match to AniList**
  button (opens `WrongShowDialog`), **Play Directly** button, and **Reveal in Folder**.

### 3. Discover (`/discover`) & Search (`/search`)

Miruro-inspired catalog lookup powered directly by AniList GraphQL:

- Instant search bar + filter bar: **Genre**, **Year**, **Season**, **Format** (`TV`,
  `Movie`, `OVA`, `ONA`, `Special`), **Status**, **Sort** (`Trending`, `Popularity`,
  `Score`, `Newest`), and a quick toggle **"In My Library Only"**.
- Every poster card shows a clear **Local Availability badge** when the user already has
  files for that AniList ID on disk, so looking up an anime immediately reveals if it is
  ready to watch.

### 4. Schedule (`/schedule`)

Weekly airing calendar (Mon–Sun) built from AniList's airing schedule:

- Highlights shows that are already in the user's **My Library** or **Watchlist**.
- Clicking any show opens its Show Page.

### 5. Show Page (`/show/:anilistId`)

Miruro-inspired detail page centered around local playback:

1. **Cinematic Banner Header**: Full-width `bannerImage` with smooth fade into canvas,
   `extraLarge` poster, title (EN/Romaji/Native), score, format, year, status, episode
   count, genres, next airing countdown, and primary actions:
   - **Play / Continue Ep N** (primary gold pill when local files exist; menu for *From
     beginning*, *Play range*, *Play with… mpv / VLC / Syncplay / Custom*).
   - **Watchlist** status & score/dates button.
   - **More menu**: *Open on AniList*, *Refresh metadata*, *Fix local match*, *Reveal
     folder*, *Copy title*.
2. **Franchise / Seasons Strip**: Built from AniList `relations` (`PREQUEL`, `SEQUEL`,
   `SIDE_STORY`, `PARENT`). Each season/part/movie card indicates whether it is already
   **On Disk**, allowing one-click jumping between Season 1, Part 2, Season 2, Movies, and
   OVAs.
3. **Synopsis**: Expandable description.
4. **Episodes & Extras Tabs**:
   - **Episodes**: Lists episodes with local availability status, watched checkmark, resume
     progress bar, parsed file tags (`1080p`, `Dual Audio`, `HEVC`, release group), variant
     selector when multiple cuts exist (e.g. `S01E10` vs `S01E10 - color`), Play button,
     Play-with menu, and Reveal in Folder. Unowned episodes appear cleanly muted so the
     full season structure is visible.
   - **Extras / Specials**: Surfaces detected `Extras/`, `NCOP`/`NCED`, OVAs and bonus
     videos attached to the show.

### 6. Watchlist (`/watchlist`) & History (`/history`)

- **Watchlist**: Tabs for `Watching`, `Planning`, `Completed`, `Paused`, `Dropped`, with
  local availability badges and quick Play when on disk.
- **History**: Chronological per-day playback log with resume/replay and clear controls.

### 7. Settings (`/settings/:page?`)

Pages:
- **Library**: Manage read-only root folders (Add Folder via OS picker, Enable/Disable,
  Remove, Last Scanned timestamp, Rescan All, Auto-scan on startup toggle).
- **Players**: Default player (`mpv`, `VLC`, `Syncplay`, `Custom`), detected binary paths
  and versions, custom executable path/arguments.
- **Playback**: Resume policy, watched threshold, auto-next countdown, AniSkip auto-skip
  rules, default speed/volume, subtitle preferences.
- **General**: Theme (Dark Moonlit / Light), title language (English / Romaji / Native),
  app language, start screen.
- **Privacy**: Exact list of contacted hosts (`graphql.anilist.co`, `s4.anilist.co`,
  `api.aniskip.com`), proxy configuration.
- **Advanced**: Log viewer, diagnostics export, library JSON export/import.
- **About & Reset**: App version, changelog, third-party licences, reset data (never
  touches media folders).

### 8. First-run Setup (`/setup`)

Three streamlined steps:
1. **Welcome**: Choose language and theme.
2. **Players**: Detect installed players (`mpv`, `VLC`, `Syncplay`).
3. **Library Folders**: Pick your first anime folder (e.g. `Downloads/`) and kick off the
   initial read-only scan, or skip and browse Discover right away.
