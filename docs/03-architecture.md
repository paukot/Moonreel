# 3. Architecture

Moonreel is one process: a Rust host that owns everything, and a WebView that shows it.
This document describes the code as it is.

## One picture

```
┌────────────────────────────── Moonreel process ──────────────────────────────┐
│                                                                               │
│  WebView (React 19 + TypeScript)                                              │
│    screens, the Moonlit design system, translations                           │
│        │  invoke(command)                    ▲  events (moonreel://…)         │
│  ──────┼─────────────────────────────────────┼──────────────────────────────  │
│        ▼                                     │                                │
│  Host (Rust, crate moonreel-desktop, in src-tauri/)                           │
│    commands, AppState, the window, the video surface, gamepads, start-up      │
│        │                                                                      │
│   ┌────┴─────┬──────────┬─────────┬──────────┬─────────┬──────────┐           │
│   ▼          ▼          ▼         ▼          ▼         ▼          ▼           │
│ library   catalog    player    trackers    tools    updates    storage        │
│   └──────────┴──────────┴─────────┴──────────┴─────────┴──────────┘           │
│                              common                                           │
└───┬──────────┬──────────┬─────────┬──────────┬─────────┬──────────────────────┘
    ▼          ▼          ▼         ▼          ▼         ▼
 Library    AniList    libmpv    AniList    mpv, VLC,  GitHub
 folders    AniSkip    in the    MyAnime-   Syncplay,  Releases
 (read      Kitsu      window;   List       ffmpeg on
 only)      (HTTPS)    players   (HTTPS)    this
                       outside              computer
```

Rules that hold everywhere:

1. **All network traffic starts in Rust**, through the one HTTP client of `crates/common`,
   which refuses every host that is not on its list ([Security model](#security-model)).
   The WebView's content security policy allows no remote origin; pictures reach it only
   through `moonreel-img://` ([Images](#images)).
2. **Library folders are strictly read-only.** Nothing in Moonreel renames, moves, writes
   or deletes inside one ([G70](17-decisions.md), [04](04-local-library.md)).
3. **The page never names a file.** A folder or a program is picked in a dialog the host
   opens ([G41](17-decisions.md)). The page sends IDs (`AnilistId`, a group, a file) and
   typed options.
4. **Business rules live in `crates/`, which never depend on `tauri`**
   ([G51](17-decisions.md)). `src-tauri/` is glue: a command reads its input, calls a
   crate and maps the error.
5. **Each module owns its tables** and is reached through its API. The SQL is in
   `crates/storage`.

## Repository layout

```
moonreel/
  README.md  DESIGN.md  AGENTS.md  CHANGELOG.md  LICENSE  THIRD-PARTY-SOURCES.md
  docs/                         these documents
  skills/<area>/<name>/         project skills for coding agents
  skills-lock.json              pinned third-party skills
  package.json                  one package, npm
  scripts/                      checks and generators (Node)
  packaging/  install.sh        what the packages are built from
  index.html  vite.config.ts    the page's entry and its build
  src/                          the page
    main.tsx                    creates the router and the query client
    app/                        routes, providers, the shell, the top bar, app-wide shortcuts
    screens/<name>/             one folder per screen of 02, and the development gallery
    features/<name>/            what several screens share: browse, catalog, diagnostics, home,
                                library, local, player, search, setup, show, updates
    components/ui/              primitives: Base UI parts, styled once
    components/                 composed components (PosterCard, Rail, EpisodeRow, …)
    nav/                        input mode, gamepad handling, spatial navigation
    api/                        the only door to the host
      ipc.ts                    the one call to invoke(), and IpcError
      commands/<area>.ts        hand-written typed wrappers
      commands.generated.ts     the command names, generated
      events.ts                 typed listeners; events.generated.ts holds the names
      images.ts                 the one place that writes a moonreel-img:// address
      window.ts                 full screen
      bindings/                 TypeScript types generated from the Rust types
      mocks/                    the mock host of dev:mock and of the tests
    locales/<tag>/*.json        translations
    styles/                     index.css and the theme generated from DESIGN.md
  src-tauri/                    crate moonreel-desktop
    src/commands/<area>.rs      the commands
    src/                        state, start-up, window, video surface, image protocol,
                                gamepad, logging, diagnostics, reset, updater glue
    capabilities/main.json      what the window may call
    tauri.conf.json             the window and the content security policy
  crates/
    common/                     IDs, CommandError, the HTTP client, paths, redaction
    storage/                    SQLite, migrations, repositories, the settings registry
    library/                    read-only scanner, file name parser, matcher, watcher
    catalog/                    AniList, Kitsu and AniSkip clients, caches, pictures
    player/                     the session, its rules, and every back end
    trackers/                   AniList and MyAnimeList accounts and two-way sync
    tools/                      finding the player programs, running other programs
    updates/                    looking for a new version, replacing an AppImage
```

## Modules

Which crate depends on which, from the `Cargo.toml` files:

| Crate | Depends on |
|---|---|
| `common` | none of Moonreel's |
| `storage`, `tools` | `common` |
| `library`, `catalog`, `trackers`, `updates` | `common`, `storage` |
| `player` | `common`, `storage`, `tools` |
| `moonreel-desktop` | all of them |

No crate except the host depends on two that do work for each other. Where one needs
another, the host joins them through a small trait: `library` gets its AniList lookup
from `catalog` this way, and `player` its skip times, episode lengths and posters.

### common (`crates/common`)

What every crate shares: the IDs ([Core types](#core-types-cratescommon)),
`CommandError`, the HTTP client and its allow-list, Moonreel's folders (`AppPaths`), the
redaction of log lines and of the diagnostics bundle, the layout of the picture cache, the
limiter that spaces the requests to a service,
the translated texts the host shows by itself, and random tokens for signing in.

### storage (`crates/storage`)

The one SQLite database: opening it, the migration runner with its backup, typed
repositories, the settings registry with every key, its type, default and range, export
and import, and "Delete all data". Detail: [07](07-data-and-storage.md).

### library (`crates/library`)

Finds the files: a read-only walk of the library folders, the file name parser, grouping,
matching to AniList and the folder watcher. Detail: [04](04-local-library.md).

### catalog (`crates/catalog`)

Metadata. The AniList client (shows, search, the lists of Home and Browse, the
schedule), per-episode titles from Kitsu, skip times from AniSkip, the cache of shows and
the cache of pictures on disk. It joins what AniList says with what is on the disk, so
that a card can say that a show is in the library. Detail:
[08](08-metadata-and-trackers.md).

### player (`crates/player`)

The playback session and its rules (resume, watched, next episode, ranges, skipping), and
the back ends: libmpv inside the window, external mpv over its control socket, and VLC,
Syncplay or a custom command that are only started. It also publishes to the desktop's
media controls. Detail: [05](05-player.md).

### trackers (`crates/trackers`)

Optional accounts on AniList and MyAnimeList: signing in, the tokens (kept in the
system's keychain, never in the database), and two-way sync of the watchlist with its
conflicts. One service in `AppState` holds the clients, says when what is sent and keeps what
waits in the database. Detail: [08](08-metadata-and-trackers.md).

### tools (`crates/tools`)

Finds mpv, VLC, Syncplay and ffmpeg on this computer and checks their versions, and owns
`Processes`, through which every other program is started
([Process and threading model](#process-and-threading-model)). Detail:
[11](11-platforms-and-packaging.md).

### updates (`crates/updates`)

Whether GitHub has a newer release, and how an AppImage replaces itself. Detail:
[12](12-updates.md).

### The host (`src-tauri`, crate `moonreel-desktop`)

Registers the commands, holds `AppState`, forwards what the modules tell to the page,
and does what needs the window: the dialogs, the video surface of the in-window player,
the image protocol, gamepads, the screen saver lock, deep links and the start-up order.
No business rule lives here.

`AppState` owns everything that lives as long as the app: the database and the settings,
the services that need them, the process registry, the video surface, the scan lock. There
is no global: a module gets what it needs passed in.

Tauri plugins in use, all on the Rust side: single instance, window state, dialog,
notification, and the updater (left out of a build with `--no-default-features`). The
page installs no plugin package ([G44](17-decisions.md)).

## Frontend

- **One route per screen**, listed in `src/app/screens.ts`, with a hash router that is created
  once in `main.tsx` ([G43](17-decisions.md)). The routes are the table in
  [02](02-screens-and-flows.md#routes). Route loaders and actions are not used.
- **A screen is loaded when it is opened**, with the translation files that only it needs, and
  the screen before it stays until both are there. Pointing at a link to a screen, or giving it
  the focus, loads it ahead. Home is part of what loads at the start.
- **Everything read from the host goes through TanStack Query**, and a query key mirrors
  its command. Nothing is retried by the page and nothing is refetched when the window
  gets the focus: what changes is told by an event, which invalidates the queries. An event
  that names a show invalidates that show and the lists it may be on, not every show. Nothing
  is dropped from the cache, so that Back finds its list. How long an answer counts as new is
  in `src/app/lifetimes.ts`, by kind of data, and follows what the host keeps
  ([07](07-data-and-storage.md#caches-and-their-limits)).
- **A long list has one tooltip and one context menu** for all its items
  (`src/components/ListParts.tsx`), and the answer to "what is on this disk" is read once for
  all cards.
- **Zustand holds small interface state only**, one store per feature: the input mode,
  the mirror of the playback session, banners, scan progress, the connection state, what
  a rail or a library view was set to. Server data never lives in a store.
- **The host is reached only through `src/api/`** ([D17](17-decisions.md)). `ipc.ts` holds
  the one call to `invoke()`; a rejection always arrives as an `IpcError` with a code.
- **Settings** are read with `settings_get_all()` and written with `settings_set`. The
  host sends no event for a changed setting: the page reads them again after a write.
- **The interface runs without the host** in `npm run dev:mock`: `src/api/mocks/` answers
  every command from fixtures, and `?mock=<name>` picks a scenario
  ([19](19-stack.md#running-the-interface-without-the-host)).

## IPC contract

A command is named `<area>_<verb>` and returns `Result<T, CommandError>`:

```rust
pub struct CommandError {
    pub code: String,                          // from the catalogue in 10; never renamed
    pub params: BTreeMap<String, ErrorParam>,  // values for the translated message
    pub retryable: bool,
    pub detail: Option<String>,                // English, for the log and diagnostics only
}
```

Rust returns codes, never text for the user: the page looks the words up
([10](10-errors-and-recovery.md#principles)). Every command body is wrapped so that a
panic reaches the page as `app.internal` and not as a dead call.

Every type that crosses the border is generated into `src/api/bindings/` from its Rust
definition, and the command and event names into two generated files. A command without
a wrapper, a wrapper without a command and an event without a payload type each fail the
type check ([19](19-stack.md#typed-ipc)). A command must also be in the list of
`src-tauri/build.rs` and allowed in `capabilities/main.json`, or the page is refused.

### Commands

100 commands. The names below are those of `src/api/commands.generated.ts`.

| Area | Commands | What they are for |
|---|---|---|
| `app` | `app_bootstrap`, `app_show_window`, `app_set_host_strings`, `app_quit`, `app_open_external`, `app_log`, `app_read_log`, `app_open_logs_folder`, `app_export_diagnostics`, `app_licences`, `app_reset`, `app_restore_backup`, `app_start_fresh` | What the page needs at its start; showing the window once the page has drawn; the texts the host shows by itself; quitting; opening a listed site in the browser; the log and the diagnostics bundle; licences; clearing caches or deleting all data; recovering a damaged database |
| `settings` | `settings_get_all`, `settings_set`, `settings_reset`, `settings_choose_path` | Reading and writing settings; resetting a page or all; picking a player's program in a dialog |
| `setup` | `setup_status`, `setup_accept_notice`, `setup_finish`, `setup_choose_path`, `setup_clear_path` | The first-run setup and what was found of the player programs |
| `local` | `local_roots_list`, `local_root_add`, `local_root_remove`, `local_root_set_enabled`, `local_scan`, `local_availability`, `local_shows`, `local_show_files`, `local_show_groups`, `local_group_files`, `local_unmatched_list`, `local_group_match`, `local_reveal_file`, `local_purge_missing` | The library folders and what was found in them ([04](04-local-library.md#what-the-rest-of-the-app-reads)) |
| `catalog` | `catalog_rows`, `catalog_taste`, `catalog_show`, `catalog_cast`, `catalog_discover`, `catalog_filters`, `catalog_schedule`, `catalog_studio`, `catalog_staff`, `catalog_character`, `catalog_search`, `catalog_search_own`, `catalog_search_metadata`, `catalog_episode_metadata`, `catalog_rematch`, `catalog_open_link`, `catalog_check_connection` | The named rows of Home, and what these can be of; one show, and its voices in every language; a filtered AniList search and its filters; what airs in a week; a studio, a person, a character; the search over the page, at AniList and among the user's own shows; AniList's entries for a title; per-episode titles; "Wrong show?"; opening a page that AniList names for a show; one small request to see whether AniList answers |
| `library` | `library_list`, `library_entry`, `library_set_entry`, `library_collections`, `library_add_collection`, `library_delete_collection`, `library_remove`, `library_set_statuses`, `library_remove_many`, `library_export`, `library_import` | My List, one show or several at a time, its collections, and its export and import |
| `progress` | `progress_set` | Marking episodes watched or not |
| `history` | `history_list`, `history_remove`, `history_clear`, `history_hide_continue`, `history_record_search`, `history_recent_searches`, `history_forget_search` | What was watched and when; recent searches |
| `stats` | `stats_overview` | Sums over the history ([02](02-screens-and-flows.md#statistics)) |
| `notifications` | `notifications_list`, `notifications_mark_read` | What the bell lists |
| `player` | `player_play`, `player_command`, `player_state`, `player_list_backends`, `player_pick_subtitle`, `player_show_playback`, `player_forget_playback` | Playback ([05](05-player.md#commands-and-events)) |
| `trackers` | `trackers_status`, `trackers_queue`, `trackers_clients`, `trackers_begin_login`, `trackers_finish_login`, `trackers_compare`, `trackers_missing`, `trackers_disconnect`, `trackers_sync_now`, `trackers_retry`, `trackers_conflicts_list`, `trackers_conflict_resolve`, `trackers_profile`, `trackers_favourites`, `trackers_set_favourite`, `trackers_show`, `trackers_recommend`, `trackers_notifications`, `trackers_activity`, `trackers_like`, `trackers_following`, `trackers_mal_profile`, `trackers_mal_show` | Accounts and sync; what an account holds beside its list, at [AniList](08-metadata-and-trackers.md#the-anilist-account) and at [MyAnimeList](08-metadata-and-trackers.md#the-myanimelist-account) |
| `updates` | `updates_check_app`, `updates_install_app`, `updates_restart_app`, `updates_cancel_app`, `updates_skip_app` | The app's own updates |

The area `local` is the library of files; `library` is My List. The names are older
than the files.

### Events

The host sends thirteen events. The page listens through `src/api/events.ts` and nowhere else.

| Event | Payload | Sent when |
|---|---|---|
| `moonreel://player/state` | `PlayerSnapshot` | The session changes; while it plays, the position at most once a second |
| `moonreel://player/next-offer` | `NextOffer` | The countdown to the next episode starts and counts |
| `moonreel://player/skip-offer` | `SkipSegment` | An intro, outro or recap can be skipped now |
| `moonreel://library/changed` | `{ anilist_id?, finished }` | What is stored about one show, or about all, changed: a scan, a match, a watched mark, a sync. `finished` when a watched mark completed the show |
| `moonreel://library/scan-progress` | `ScanProgress` | A scan moves on ([04](04-local-library.md#when-a-scan-runs)) |
| `moonreel://app/connection` | `{ service, online }` | A request to a service failed for want of a connection, or worked again |
| `moonreel://notify/toast` | `{ code, params, level }` | The host has something to say that no command answered. A code, never text |
| `moonreel://notifications/changed` | `{ unread }` | A notification came, went or was read |
| `moonreel://trackers/sync` | `{ tracker, step }` | A sync started, moved on by a show or finished with its report or error; something else waits for the tracker; the favourites or the suggestions were read |
| `moonreel://trackers/conflict` | `{ tracker, anilist_id }` | A show was found that the user has to decide about |
| `moonreel://updates/app` | `AppUpdate` | The state of the app's update changes |
| `moonreel://input/gamepad` | `{ action, make, pressed, repeat }` | A gamepad button or direction and the kind of controller it came from, while Moonreel's window has the focus ([14](14-i18n-and-accessibility.md#input-modes)) |
| `moonreel://auth/callback` | `{ tracker, error }` | The browser came back from a tracker sign-in, which has succeeded or failed |

## Images

The page loads pictures only from `moonreel-img://`. The host answers `GET` and nothing
else, and an address with a query is refused.

| Address | What it is | Where it comes from |
|---|---|---|
| `cover/<anilist id>/<width>` | The poster of a show, 160, 240, 320 or 480 px wide | AniList's CDN, by way of the picture cache |
| `banner/<anilist id>/<width>` | The wide picture of a show, 960 or 1920 px wide | The same |
| `anilist-asset/<path>` | A character's or staff member's portrait, the cover of a recommendation, as it is | `https://s4.anilist.co/<path>`; a path with `..` or a backslash is refused |
| `episode-thumb/<file id>/<width>` | A frame of a local episode, 320 or 640 px wide | Made by `ffmpeg` from the file, about two and a half minutes in |

- The addresses are written in one place, `src/api/images.ts`, and drawn by one component,
  `src/components/Picture.tsx`. It offers all widths of a picture and says how wide its box
  is, and the WebView asks for the one that fits.
- A picture is fetched once, at most 8 MiB, in the largest size AniList has. The narrower
  ones are made from that file when they are first asked for, as JPEG, four at a time and
  away from the threads that answer commands
  ([G86](17-decisions.md)). One that is not wider than what is asked for, has see-through
  parts or cannot be decoded (AVIF) is answered as it is.
- Every file lies in `<cache>/images/` and counts towards `storage.image_cache_mb` (500 MiB
  by default), portraits, frames and the narrower ones too
  ([07](07-data-and-storage.md#caches-and-their-limits)).
- An answer may be kept for a year (`max-age=31536000, immutable`). The WebView keeps it in
  memory and asks once for each address while the app runs
  ([S25](appendix-b-open-spikes.md#s25-caching-of-moonreel-img)), so a cover that AniList
  has changed is seen from the next start on. How many pictures out of view stay in memory
  is WebKit's to decide, within a moderate limit ([G87](17-decisions.md)).
- A picture that cannot be had is a 404: the page shows its placeholder, and the next
  visit tries again.
- At most three frames are made at a time, each with 15 s to finish. The video is only
  read. Without `ffmpeg` there is no thumbnail, and nothing else is missing.

## Security model

- **Content security policy:** `default-src 'self'`, pictures from `'self'` and
  `moonreel-img:`, connections to `ipc:` only, inline styles allowed. No remote script,
  style, font, frame or request.
- **Capabilities:** the window may listen to events, read and set full screen, and call
  the 100 commands, each allowed by name. It has no `shell`, `fs` or `http` permission.
- **HTTP allow-list:** `graphql.anilist.co`, `s4.anilist.co`, `api.aniskip.com`,
  `kitsu.app`, `myanimelist.net`, `api.myanimelist.net`, and for updates `github.com`,
  `raw.githubusercontent.com`, `codeload.github.com`, `objects.githubusercontent.com` and
  `release-assets.githubusercontent.com`. A clippy rule bans the HTTP library outside
  `crates/common`. The list for users is in
  [13](13-legal-and-distribution.md#privacy).
- **Opening the browser:** `app_open_external` opens pages of `anilist.co`,
  `myanimelist.net` and `github.com`, of GitHub only Moonreel's own pages, and of YouTube and
  Dailymotion only the page of a video. `catalog_open_link` opens a page only if AniList names it
  for the show in question, over `https` and at a public name.
- **Paths:** no command takes a path from the page ([G41](17-decisions.md)).
- **Other programs** get an argument list, never a shell line, and a title or file name is
  always one argument.
- **Secrets:** tracker tokens are kept in the system's keychain. They are never in the
  database, a setting, a log line, an event or the diagnostics bundle.
- **Text from outside** (titles, synopses, file names) reaches the page as text, never as
  markup.
- **Nobody is contacted before the first-run notice is accepted.** Until then a scan
  matches nothing and no list is fetched.

## Process and threading model

- **One process.** A second start hands its arguments to the first and ends; that is how
  a `moonreel://auth/…` link reaches the running app. While a sign-in to MyAnimeList waits,
  the host also listens on `127.0.0.1` for the browser that comes back
  ([08](08-metadata-and-trackers.md#sign-in-flow-in-the-app)).
- **The runtime is Tokio, started by Tauri.** Module APIs are `async`. Work that blocks
  goes through `spawn_blocking`: the walk of a library folder, the picture cache's files.
  SQLite is reached through `sqlx`, which is async, with one connection for writes and a
  small pool for reads.
- **libmpv has threads of its own.** Its events are read on a dedicated thread and handed
  to the session; drawing happens on GTK's main thread
  ([05](05-player.md#in-window-back-end-embedded)).
- **Gamepads are read on a thread of their own**, every 16 ms.
- **Start-up order:** folders and storage, settings, the catalog and the updater, the
  services that need the database (the player among them), then the window. The page
  shows the window itself once it has drawn (`app_show_window`); a page that never does
  gets its window shown all the same, so that it can be seen and closed. Scans, the
  folder watcher, tracker sync and the airing notifier start last and hold the window up
  for nothing. A database that cannot be opened does not stop the start: the page shows
  what is wrong and what can be done.
- **Other programs** are started through the one `Processes` registry of `crates/tools`:
  nothing on standard input, an environment that is built on purpose, a process group of
  their own. All of them end with Moonreel, except a launch-only player, which is started
  for the user to go on with. The user's own programs get the environment Moonreel was
  started with, without what an AppImage adds for itself. The one exception today is the
  `ffmpeg` of the frame thumbnails, which the image protocol starts directly.
- **Closing the window** ends the app, unless a player is running that goes on without
  it; then the window hides and the app ends with the session
  ([02](02-screens-and-flows.md#window-and-os-behaviour)).
- **SIGTERM, SIGHUP and SIGINT** end the app in order: the position is saved and the
  players are closed first.
- **A page whose process dies** is loaded again. What it showed is in the host.

## Logging

`tracing`, into one file per day in Moonreel's log folder, the newest seven kept
([G46](17-decisions.md)). The level is `advanced.log_level`: `error`, `warn`, `info`
(default) or `debug`. The page writes into the same log with `app_log`.

Every line is redacted on its way to the file: a URL keeps its scheme, host and first
path segment, credentials in a URL go, and the home folder becomes `~`. Search text and
show titles are written at `debug` only. The diagnostics bundle is scrubbed once more,
because it is meant to be attached to a public report
([10](10-errors-and-recovery.md#logs)).

Three lines at `info` say how the start went, each with the milliseconds since the program
began: the database is open, the first command is answered, the window is shown.

## Core types (`crates/common`)

| Type | Meaning |
|---|---|
| `AnilistId(u32)` | A show, as AniList numbers it. The identity of a show everywhere |
| `MalId(u32)` | The same show on MyAnimeList, for AniSkip and the MAL tracker |
| `LocalId(i64)` | The number of a folder of the library (`local_groups`) without an AniList ID |
| `WantedShow` | A show as the page names it: `{ anilist }` or `{ local }` |
| `EpisodeNumber(String)` | An episode as text (`"1"`, `"12.5"`). Identity is the text; order is by `sort_value()` |
| `CommandError` | See [IPC contract](#ipc-contract) |

Times are UTC, as Unix seconds. `ids.rs` still holds types of the time before the pivot
(`Mode`, `QualityPref`, `SourceRef`, `SourceShow`), which the database and a few
commands still carry and nothing acts on.
