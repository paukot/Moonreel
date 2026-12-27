# 3. Architecture

## One picture

```
┌────────────────────────── Moonreel process ──────────────────────────┐
│                                                                       │
│  WebView (React 19 + TypeScript)                                      │
│    screens, design system, i18n, spatial navigation                   │
│        │  invoke(command)            ▲  events (moonreel://…)         │
│  ──────┼─────────────────────────────┼──────────────────────────────  │
│        ▼                             │                                │
│  Tauri host (Rust, crate moonreel-desktop)                            │
│    commands, app state, window, tray, deep links, gamepad             │
│        │                                                              │
│   ┌────┴─────┬──────────┬───────────┬──────────┬──────────┬────────┐  │
│   ▼          ▼          ▼           ▼          ▼          ▼        ▼  │
│ engine    catalog     player    downloads   trackers   storage  tools │
│                                                         updates       │
└───┬──────────┬──────────┬───────────┬──────────┬──────────────────────┘
    │          │          │           │          │
    ▼          ▼          ▼           ▼          ▼
 sh + ani-cli  AniList   libmpv     yt-dlp     AniList, MAL,
 + bridge      AniSkip   (in-proc)  ffmpeg     Kitsu APIs
 (subprocess)  (HTTPS)   or mpv/    (sub-      (HTTPS)
    │                    IINA/VLC   process)
    ▼                    (subprocess
 source site             + socket)
 (via curl)
```

Rules that hold everywhere:

1. **All network traffic originates in Rust** or in a subprocess Rust started. The
   WebView's content security policy allows no remote origins except image loads through
   the app's own `moonreel-img://` protocol (see [Images](#images)).
2. **The source site is only ever contacted by ani-cli's own code**, running in the
   engine subprocess, or by the player and download tools fetching a stream URL the
   engine returned.
3. **The frontend never sees a file path it can write to** and never builds a shell
   command. It sends IDs and typed options.
4. **Each module owns its tables.** Other modules go through its API, not its tables.

## Repository layout

The plan for the whole build. A folder appears with the phase that first needs it.

```
moonreel/
  README.md  DESIGN.md  AGENTS.md  LICENSE
  docs/                         these documents
  skills/<area>/<name>/         project skills for coding agents (AGENTS.md lists them)
  skills-lock.json              third-party skills, pinned by commit and hash
  package.json                  one package, npm
  scripts/                      checks and generators; licences/ holds standard licence texts
  THIRD-PARTY-SOURCES.md        sources of bundled GPL and LGPL programs, per release
  src/                          React frontend
    app/                        routing, providers, shell layout
    screens/                    one folder per screen in 02-screens-and-flows.md
    components/ui/              design-system primitives (DESIGN.md components)
    components/                 composed components (PosterCard, EpisodeRow, …)
    features/                   player overlay, downloads, trackers, setup
    api/                        typed wrappers over invoke() and events
    api/bindings/               TypeScript types generated from the Rust types (19-stack.md)
    api/mocks/                  fixtures for the browser mode without a host, and for tests
    nav/                        spatial navigation and input-mode handling
    locales/<lang>/*.json       translations (14-i18n-and-accessibility.md)
    styles/theme.generated.css  Tailwind v4 @theme generated from DESIGN.md
  src-tauri/                    crate moonreel-desktop: commands, state, window
    capabilities/               Tauri permission files
    notices/                    third-party licence texts, made by the build, ignored by Git
    tests/                      cross-crate integration tests
  crates/
    engine/                     ani-cli runner: active pack, modes, self-test
    catalog/                    AniList client, AniSkip client, image cache
    player/                     PlayerPort and its back ends
    downloads/                  queue, tool drivers, naming
    trackers/                   Tracker trait, three clients, sync engine
    storage/                    SQLite, migrations, repositories
    tools/                      tool discovery, version checks, managed installs
    updates/                    manifest, signatures, verified downloads, pack install
    common/                     ids, error type, time, paths, the one HTTP client
  engine/
    bridges/<provider>-<n>/moonreel-bridge.sh   bridge files, one folder per bridge
    shims/                      menu stand-in used by fallback mode
    manifest/                   builds and checks the manifest, its public keys; signing is by hand
    fixtures/                   fake ani-cli scripts and captured outputs for tests
```

Conventions: npm only, no Python, Rust tests in
`tests/` or `_test.rs` companions, frontend tests beside the source as `*.test.ts(x)`,
`thiserror` enums per crate, commands return `Result<T, CommandError>`.

## Modules

Each module has one job, a small API and named dependencies.

### engine (`crates/engine`)

Runs ani-cli. The only module that starts a shell.

```rust
pub trait Engine {
    async fn source_ref(&self, show: WantedShow, mode: Mode)   // where the page's show is
        -> Result<SourceRef, EngineError>;
    async fn search(&self, query: &str, opts: SearchOpts) -> Result<Vec<SourceShow>, EngineError>;
    // `wanted` is the show the address was asked for: two shows can have one address.
    async fn episodes(&self, wanted: Option<AnilistId>, show: &SourceRef, mode: Mode)
        -> Result<Vec<EpisodeNumber>, EngineError>;
    async fn refresh_episodes(&self, wanted: Option<AnilistId>, show: &SourceRef, mode: Mode)
        -> Result<Vec<EpisodeNumber>, EngineError>;               // past the kept list
    async fn resolve(&self, wanted: Option<AnilistId>, show: &SourceRef, ep: &EpisodeNumber,
        mode: Mode) -> Result<Resolved, EngineError>;
    async fn self_test(&self) -> EngineHealth;
    fn status(&self) -> EngineStatus;   // active pack, mode (Bridge | Fallback), mode scope,
                                        // runtime paths, the script's user agent
}

pub struct SearchOpts { pub mode: Mode, pub exact: bool }

pub struct Resolved {
    pub links: Vec<StreamLink>,           // best quality first, never empty
    pub anilist_id: Option<AnilistId>,    // the ID the show is known by, or has just got
    pub title: Option<String>,            // only in fallback mode, from the script's history file
}

pub enum WantedShow { Anilist(AnilistId), Local(LocalId) }   // in crates/common
```

`EngineService` implements it for the app. It also offers the status and the health banner as
values that can be watched.

`mode` is always passed. Whether it changes a search or an episode list depends on the
pack's `mode_scope` ([04](04-engine-ani-cli.md#the-engine-pack)); with ani-cli 5.2.4 it
only matters for `resolve`.

What the engine has to know about shows it asks through the trait `Shows`, which the host
wires to `catalog`: the titles to search the source by, which of some results a show is, and
the correction of a wrong guess that a resolve has shown.

Types, modes, pack handling and failure modes: [04-engine-ani-cli.md](04-engine-ani-cli.md).
Depends on: `tools` (shell and curl paths), `storage` (pack table, health log). It does
not depend on `updates`: the host hands it what the signed list says about packs as a
`PackList` of `crates/common`. It runs the pack it is told to use, marks it active, checks its
hashes before every start, decides the mode, runs the self-test, and can test another
installed pack beside the active one.

### catalog (`crates/catalog`)

Metadata that is not ani-cli's: AniList (search by title, media details, trending,
seasonal, airing schedule, relations) and AniSkip (skip segments by MAL ID and episode).
Owns the metadata cache and the image cache, and which show a source result is: it matches,
corrects and identifies. It does not depend on `engine` or `player`. The host gives it both
through two traits: `Source` resolves an episode to learn an ID, and `Moves` is told when a
show gets another ID, so that a running session, the engine's lists and the page follow.
Depends on: `storage`. Detail:
[08-metadata-and-trackers.md](08-metadata-and-trackers.md).

### player (`crates/player`)

One interface, `PlayerPort`, with three kinds of back end: in-window libmpv, external
mpv/IINA over the control socket, and launch-only players. Owns the playback session
state machine and the rules for resume, watched and auto-next. One task owns the session;
the rest of the app sends it commands and watches its snapshots. Depends on: `engine`,
`storage`, `tools`. Detail: [05-player.md](05-player.md).

### downloads (`crates/downloads`)

The queue, its workers, the yt-dlp and ffmpeg drivers, naming and the offline file index.
One task owns the queue. What it asks about a show, its titles and how long an episode is,
comes through the trait `ShowNames`, which the host wires to `catalog`. The trash is the trait
`Trash`, since it belongs to the desktop. Depends on:
`engine`, `storage`, `tools`. Detail: [06-downloads.md](06-downloads.md).

### trackers (`crates/trackers`)

`Tracker` trait, AniList, MyAnimeList and Kitsu clients, the sync queue and conflict
rules. Detail: [08-metadata-and-trackers.md](08-metadata-and-trackers.md).

### storage (`crates/storage`)

One SQLite database, migrations and typed repositories. Also the settings registry: the
type, default, limits and allowed writer of every key in [09](09-settings.md). Detail:
[07-data-and-storage.md](07-data-and-storage.md).

### tools (`crates/tools`)

Finds or installs the external programs Moonreel needs: a POSIX shell with sed and grep,
curl and curl-impersonate, mpv, yt-dlp, ffmpeg, and optionally VLC, IINA and Syncplay.
Owns discovery, version checks and the managed-install folders; the downloading itself
goes through `updates`' verified download. It also holds the one owner of every program
Moonreel starts, `Processes`: `engine` runs one to its end with a time and an output limit,
`player` starts one that stays, `downloads` follows one line by line until it ends or is
stopped, and the host ends them all when the app ends. Depends on: `updates`. Detail: [11-platforms-and-packaging.md](11-platforms-and-packaging.md#tools).

### updates (`crates/updates`)

Fetches the engine manifest and verifies its signature; offers one verified download
(URL, expected SHA-256, size limit) that packs and managed tools both use; installs packs
and chooses the active one by the rules in [12](12-updates.md#choosing-a-pack).
It switches packs and tests a new one through a small trait the host wires to `engine`, so the
two crates do not depend on each other; what both know of a pack is in `common`. Depends on:
`storage`. It also looks for a newer version of the app, keeps
what is known of it and puts a new AppImage in the place of the running one. Fetching it and checking its
signature is done in the host, with Tauri's updater plugin. Detail:
[12-updates.md](12-updates.md).

### host (`src-tauri`, crate `moonreel-desktop`)

Glue only: registers commands, holds `AppState`, forwards module events to the WebView,
owns the window, tray, deep links, single-instance lock, gamepad polling and sleep
inhibition. The media controls of the OS are part of `player`
([05](05-player.md#os-media-controls)); the host only hands it the window's handle, which
Windows needs. No business rules live here, and no crate in `crates/`
depends on `tauri` ([G51](17-decisions.md)).

## Core types (`crates/common`)

```rust
pub struct AnilistId(pub u32);
pub struct MalId(pub u32);
pub struct LocalId(pub i64);              // a show without an AniList ID, see unmatched_shows
pub struct EpisodeNumber(pub String);     // "1", "12", "12.5": upstream's text, never parsed to float for identity
pub enum Mode { Sub, Dub }
pub enum QualityPref { Best, Worst, Height(u16) }

pub struct SourceRef {                    // how the engine addresses a show
    pub provider: String,                 // "miruro"; changes when upstream switches source
    pub kind: SourceRefKind,
}
pub enum SourceRefKind {
    Bridge { token: String },             // opaque string the bridge got from search
    Fallback { query: String, index: u32, title: String },   // title empty: not known yet
}

pub struct SourceShow {
    pub source_ref: SourceRef,
    pub title: String,
    pub anilist_id: Option<AnilistId>,    // always Some in bridge mode
    pub local_id: Option<LocalId>,        // set by the engine where anilist_id is None
    pub mal_id: Option<MalId>,
}

pub struct StreamLink {
    pub quality: String,                  // "1080p", "480", "default": upstream's text
    pub server: String,
    pub url: String,
    pub referer: Option<String>,
    pub origin: Option<String>,
    pub hls: bool,
    pub audio_url: Option<String>,
    pub subtitle_url: Option<String>,
}
```

`EpisodeNumber` sorts by its numeric value for display and "next episode", but is compared
and stored as text.

## Process and threading model

- **Async runtime:** Tokio, started by Tauri. Module APIs are `async`.
- **Blocking work** (file hashing, archive extraction) runs through `spawn_blocking`.
- **SQLite** is reached through `sqlx`, which is async: a pool of one connection for
  writes and a small read-only pool, both in WAL mode
  ([07](07-data-and-storage.md#database)).
- **Subprocesses** are spawned with a cleared, explicitly built environment
  ([04](04-engine-ani-cli.md#environment)), their own process group (Unix) or job object
  (Windows) so a timeout or app exit kills the whole tree, piped stdio, and no console
  window on Windows (`CREATE_NO_WINDOW`).
- **The environment of a program of the user's**, a player or the browser, is the user's own: it
  needs their display, sound and theme settings. When Moonreel runs from an AppImage, what the
  image added goes first: `APPDIR`, `APPIMAGE`, `ARGV0`, `OWD`, `PYTHONDONTWRITEBYTECODE`,
  the `GTK_THEME` its GTK hook sets, the `/usr/share` that the hook puts into `XDG_DATA_DIRS`,
  and every path into the image in any variable, so that the program does not load the
  image's libraries. Such a program is
  left running when Moonreel ends. The browser and the file manager start in the home folder, not
  in the image. An AppImage can stay mounted all the same until every program that Moonreel
  started and left running has ended: they inherit the descriptors that the AppImage runtime
  watches, and Moonreel does not close them.
- **The environment of a download tool** is: `PATH`, `SystemRoot` (Windows), `HOME`, `TMPDIR` and
  `TEMP` (both the scratch folder: the packaged yt-dlp unpacks itself there) and
  `LANG=C.UTF-8`, because their messages are read. yt-dlp also gets the proxy variables of the
  system, or `all_proxy` alone when `network.proxy` is set. ffmpeg gets `http_proxy`,
  and `no_proxy` of the system unless `network.proxy` is set, and is not started with a proxy it
  cannot use
  ([06](06-downloads.md#3-choose-the-tool)).
- **Engine calls** are serialised per kind: at most one `search`, two `episodes` and two
  `resolve` calls run at once, with a 1-second minimum gap between process starts. This
  protects the source site and avoids tripping its rate limits.
- **libmpv** runs its own threads. Its event loop is drained on a dedicated thread that
  forwards events into a Tokio channel. Render callbacks are marshalled to the UI thread
  of the platform toolkit ([05](05-player.md#in-window-back-end-embedded)).
- **Startup order:** logging → storage → settings → catalog → tools discovery → engine status → player → host window
  shown → (background) manifest check, catalog tidy-up and warm-up, tracker sync, download queue
  resume. What of it contacts a server waits until the first-run notice is accepted, and the
  queue until the setup is finished ([02](02-screens-and-flows.md#first-run-setup)).
  The window must be interactive before any network call returns. The host creates
  the window itself (`"create": false` in `tauri.conf.json`), because Tauri makes the
  windows of its configuration before the setup function runs. A database that cannot be
  opened does not stop the start: `app_bootstrap` carries the storage error.
- **Shutdown order:** stop accepting commands → end the download of a new version, or wait for its
  file to be written → at the same time, put running downloads back into the queue, persist the playback position and stop the in-window player or tell a
  controlled external player to quit, and end the installations of tools → flush storage → kill remaining subprocess groups.
  Each step has at most 10 seconds. From the last one on no program can be started, so
  nothing outlives the app. SIGTERM, SIGHUP and SIGINT run all of it. A crash, SIGKILL or the
  loss of the display server skips all of it.
- **After the end**, once the windows are gone and the files are closed, comes what cannot be done
  while the app runs: the files of "Delete all data" go, and Moonreel starts again where that was
  asked for, after an update or a repaired database. It is started like a program of the user's,
  from the AppImage it runs from or from its own file (`src-tauri/src/restart.rs`). Tauri's own
  restart is not used: it starts whatever `APPIMAGE` names, which may be another program, hands on
  the environment of the image, and never gets to this point. A Quit wins over a restart, and once
  the app is ending no restart can be asked for any more.
  Launch-only players (VLC, Syncplay, custom command) are started detached and are not
  killed by it; Stop and a new play close them ([05](05-player.md#launch-only-back-ends-vlc-syncplay-custom)). Closing the window is not always a shutdown: with a controlled external player
  running the process stays alive without a window until the session ends
  ([02](02-screens-and-flows.md#window-and-os-behaviour)).

## Frontend

| Concern | Choice | Note |
|---|---|---|
| Build | Vite | |
| UI | React 19, TypeScript strict | |
| Styling | Tailwind CSS v4, tokens from `DESIGN.md` | [18](18-design-workflow.md) |
| Routing | React Router in data mode, with a hash router created once outside the React tree | One route per screen in [02](02-screens-and-flows.md). No route loaders or actions for host data: TanStack Query owns it ([G43](17-decisions.md)) |
| Server-state cache | TanStack Query over `invoke()` | Query keys mirror command names |
| Local UI state | Zustand, one small store per feature | No global mega-store |
| Lists and grids | TanStack Virtual | Poster grids and long episode lists must virtualise |
| i18n | i18next + react-i18next | [14](14-i18n-and-accessibility.md) |
| Icons | Lucide | |
| Accessible building blocks | Base UI (dialog, menu, select, combobox, tooltip and the like), unstyled | Wrapped once in `src/components/ui/` and styled with the theme |
| Spatial navigation | Own focus manager in `src/nav/` | Rules in [14](14-i18n-and-accessibility.md#spatial-navigation) |

Package names, versions and what each was chosen over are fixed in
[19-stack.md](19-stack.md), which also says which picks the builder may swap. The rules
that may not change:
typed IPC only through `src/api/`, tokens only from the theme, and strings only from
`src/locales/`.

## IPC contract

Commands are named `<module>_<verb>` in snake case. Events are named
`moonreel://<module>/<topic>`. Two things keep the two sides from drifting
([19](19-stack.md#typed-ipc)): the TypeScript types for everything that crosses IPC are
generated from the Rust types, and the list of command names is generated from the
handler list and checked by a test. The wrappers in
`src/api/` are written by hand against those types.

Every command returns `Result<T, CommandError>`:

```ts
type CommandError = {
  code: string;                 // "engine.cloudflare_blocked" — catalogue in 10-errors-and-recovery.md
  params?: Record<string, string | number>;   // values for the translated message
  retryable: boolean;
  detail?: string;              // English, for logs and the diagnostics view; never shown as the main message
};
```

### Commands

Arguments and results are abbreviated; the documents named in the last column define the
types.

| Command | Purpose | Detail |
|---|---|---|
| `app_bootstrap()` | Everything the shell needs at start: settings, engine status, the health banner, the project's messages, what the first run has recorded, tracker accounts, version, install kind and the address of the repository; the storage error, and with a damaged database the date of its backup | 02 |
| `app_close_answer(choice)` | What the user says to the question that closing the window raised: `keep`, `pause` or `cancel` | 02 |
| `app_open_external(url)` | Open a page in the browser: `https` on `anilist.co` and `myanimelist.net`, and on `github.com` only the pages of ani-cli's and of Moonreel's own repository | 13 |
| `app_licences()` | The licence of Moonreel, and every package the app carries with its version, licence and texts, read from the `notices` folder among the resources. A build without it answers with empty lists | 13 |
| `app_export_diagnostics(removeTitles)` | Ask where and write the diagnostics bundle; `false` when the dialog was closed | 10 |
| `app_read_log(level)` | The newest 500 entries of the log at `level` or graver, the newest first: today's file and the one before | 10 |
| `app_open_logs_folder()` | Open the folder of the log files in the file manager | 10 |
| `app_log(level, message)` | Forward a frontend error to the log file | 10 |
| `app_open_logs_folder()` | Open the logs folder in the OS file manager | 10 |
| `app_show_window()` | The page has drawn itself and listens to `moonreel://notify/toast`: the window it started in is shown, and what the engine updates have told so far is handed on. If the page does not call it, both happen 5 s after it has loaded. A closed window stays closed when its page is loaded again | 03 |
| `app_set_host_strings(map)` | Hand the host the translated strings it needs for the tray, notifications and mpv hints | 14 |
| `app_restore_backup()` / `app_start_fresh()` | For a database that is damaged (`storage.corrupt`), and refused otherwise. The app restarts ([10](10-errors-and-recovery.md#damaged-data)) | 10 |
| `app_quit()` | End the app, and with it a session that would outlive the window | 02 |
| `app_reset(scope)` | `image_cache`, `metadata_cache` or `everything`, after which the app ends. Settings have `settings_reset` | 07 |
| `settings_get_all()` / `settings_set(key, value)` / `settings_reset(page?)` | Read, write and reset settings | 09 |
| `settings_choose_path(key)` | Opens the OS folder or file dialog in Rust for a path setting (download folder, temp folder, player paths) and stores the result; returns the new value or `null` if cancelled. A program that does not answer as that player is `app.setting_invalid` | 09 |
| `setup_accept_notice()` / `setup_finish(anicli_offered)` | The notice of the first run was accepted; the first run is over, and whether the history of ani-cli was offered in it. Both answer the `SetupRecord` of `app_bootstrap`. Only these write the `setup.*` keys | 02, 09 |
| `setup_status(refresh?)` | First-run and tools page. How Moonreel was installed, whether the signed list is there, the package command, and each tool: the copy in use, the file chosen by hand, Moonreel's own copy, what could be downloaded or why nothing can, the installation that runs and how the last one failed. Contacts nobody. `refresh` looks for the programs again | 11 |
| `setup_load_list()` | Gets the signed list, and nothing else. Never contacts the source | 11, 12 |
| `setup_install(tool)` / `setup_cancel(tool)` | Begins an installation, or ends it. Both answer at once: the end is told by `moonreel://setup/progress` and `setup_status` | 11 |
| `setup_remove(tool)` | Deletes Moonreel's own copy. `setup.in_use` while downloads run | 11 |
| `setup_choose_path(tool)` / `setup_clear_path(tool)` | The first opens the OS file dialog in Rust, checks the chosen program and stores it; returns the path, or `null` if cancelled. The second goes back to the copy that is found | 11 |
| `engine_status()` | `EngineStatus`: pack, its ani-cli version and origin, mode and why it is limited, how its last use ended, mode scope, runtime paths, user agent; without a pack only the reason. Also part of `app_bootstrap` | 04 |
| `engine_search(query, opts)` | Search the source. A result without an AniList ID carries a `local_id` | 04 |
| `engine_episodes(show, mode, refresh?, by_user?)` | Episode list of a show named by `{ anilist }` or `{ local }`. `refresh` skips the kept list. `by_user`: the user opened or refreshed the list, so a new engine pack may be tested behind it ([12](12-updates.md#the-test-of-a-new-pack)) | 04 |
| `engine_self_test()` | Run the health check, which counts as the user's own use of the source: the pack that was tested, and each step with its duration and, if it failed, its `CommandError` | 04 |
| `engine_packs()` | `EnginePacks`: the installed packs and those that can be installed, with their state, test, pin and use; which are being tested now; the last check and its error; the newest pack, unless it is in use; the newer app a newer pack needs | 12 |
| `engine_check_updates()` / `engine_install_pack(id)` / `engine_use_pack(id \| null)` / `engine_remove_pack(id)` | Pack management. `engine_install_pack` takes the newest pack only, and takes a pin on another one away; `engine_use_pack` installs any listed one, pins it and uses it, and `null` unpins. Each answers `EnginePacks` | 12 |
| `engine_fetch_untested()` / `engine_accept_untested(sha256)` / `engine_discard_untested()` | The escape hatch: fetch and check; then install, test and, if it passes, activate; or drop it, which also ends a fetch. Fetching answers what it is: unchecked with version, checksum and size, or a pack that is installed or listed already. Accepting answers the verdict and the step that stopped it, and tests a script again that was accepted before | 12 |
| `engine_repair()` | Choose among the installed packs again when none runs, and put the bundled one back. Contacts nobody. Answers `EngineStatus`, or fails with the reason | 12 |
| `catalog_home(part, refresh?)` | Rails for Home, in two parts that fail apart. `local`: Continue watching and the planned shows, from the database alone. `listings`: the trending and season lists as cached, each with `fetched_at` and `stale`; `refresh` asks AniList for the stale ones first | 08 |
| `catalog_show(show, refresh?)` | Show page data of a show named by `{ anilist }` or `{ local }`, merged with local state. Today: the title, the source reference and, per episode, the saved position, the watched mark and `resume_at`, where playing would go on; and what AniList said of the show (`info`), from the cache, with `fetched_at` and `stale`; the list entry (`library`: status and progress), `needs_check`, for an entry that was guessed, `source_title`, what the source calls the show, and `moves_along`, whether what was recorded here goes along when the show is given another entry. It never asks the source, and asks AniList only with `refresh`, for a show that is stale | 08 |
| `catalog_match_results(results)` | Which AniList show each result of a search is: `matched`, `tentative` or `unmatched`, with the AniList ID or the local ID, the confidence and list-level show data; or `hidden`, for one that is not to be shown. Answers without AniList too, with `complete: false`, and with `retry_after_s` when a pause AniList asks for is in the way; a newer call ends the wait of an older one | 08 |
| `catalog_open_result(result, guess)` | Keeps the guess for a result that is opened or played, unless the source or the user has said already which show it is. Answers with the `{ anilist }` or `{ local }` to go on with | 08 |
| `catalog_identify(local_id)` | Learns the AniList ID of a show that has none, by one resolve | 08 |
| `catalog_search_metadata(title)` | AniList lookup for re-matching | 08 |
| `catalog_check_connection()` | Retry of the offline banner: one small request to AniList, never to the source, and the page asks for no search or episode list after it. The connection event tells what it found | 02 |
| `catalog_rematch(show, to)` | Fix a wrong match. `show` is `{ anilist }` or `{ local }`, `to` is another `{ anilist }` or a result, `{ source }`. Answers with the show to go on with; `engine.result_shifted` for another `{ anilist }` when no address leads to the show any more | 08 |
| `player_play(request)` | Start a playback session. Answers with its ID at once; how it goes is told by `player/state` | 05 |
| `player_command(cmd)` | pause, seek, volume, speed, subtitle, quality, next, previous, stop, and the answer to "was it watched?" | 05 |
| `player_state()` | Current session snapshot, or `null` before the first session | 05 |
| `player_list_backends()` | The back ends of this build, and which are available on this machine | 05 |
| `library_list(filter)` | The shows of one list (`filter.status`), the one added last first, and the size of every list. The page sorts and filters them | 07 |
| `library_set_entry(anilist_id, patch)` / `library_remove(anilist_id, options)` | Put a show on a list or on another one, or change its score, dates, rewatch count or notes (`patch`: only what is to change; only a `status` puts a show on a list), or take it off; `options.forget_progress` forgets what was watched too | 07 |
| `progress_set(anilist_id, episodes, watched)` | Mark one episode or a list of them as watched, or take the marks away | 07 |
| `history_record_search(query)` | Keep a search the user made in the search field or picked from the recent ones, while `search.remember` is on. `engine_search` keeps nothing: it also runs when a list of results is fetched again | 07 |
| `history_recent_searches()` / `history_forget_search(query)` | What was searched before, newest first, and forgetting one | 07 |
| `history_hide_continue(anilist_id)` | Take a show out of Continue watching until it is watched again | 07 |
| `history_list(range)` / `history_remove(id)` | Sittings, newest first, `range.limit` at a time from `range.before` on; taking one out | 07 |
| `history_clear(scope)` | Clear `events`, `progress`, `searches` or `all` | 07 |
| `library_export()` / `library_import()` | The library as one file. Rust opens the OS save or open dialog; null when the user closes it | 07 |
| `history_import_anicli(preview)` | Take ani-cli's history into the library, or with `preview` only say what that would do | 07 |
| `downloads_enqueue(items)` | Add jobs, for shows with an AniList ID; answers which were added and which refused | 06 |
| `downloads_list()` / `downloads_command(target, command)` / `downloads_reorder(ids)` | Queue control. `target` is `"all"` or `{ job: id }`. `command` is `pause`, `resume`, `cancel`, `retry`, `move_to_top`, `clear_finished`, and for a failed job `add_to_library`, `replace`, `keep` or `use_sub`. Each answers with the jobs in order and a `QueueSummary` | 06 |
| `downloads_estimate(items)` | Before anything is added: about how many bytes, how many are free, whether that is enough, and `downloads.tool_missing` when nothing could be downloaded | 06 |
| `downloads_files(anilist_id?)` | The downloaded files, of one show or of all, with the title in the set language | 06 |
| `downloads_delete_file(id, permanently)` | To the trash. Only with `permanently` for good; without a trash it answers `downloads.trash_unavailable` and deletes nothing | 06 |
| `downloads_forget_file(id)` | Takes a file that is gone off the list, after one more look: `false` when it is back, and what is stored is put right. No file is touched | 06 |
| `downloads_reveal_file(id)` | Show a downloaded file in the OS file manager. Rust finds the path from the ID | 06 |
| `downloads_rescan()` / `downloads_clean_missing()` | Look which files are there: `{ checked, missing }`. Forget those that are gone: how many | 06 |
| `downloads_template_example(template)` | What a file would be called, or `app.setting_invalid` | 06 |
| `trackers_accounts()` / `trackers_begin_login(tracker)` / `trackers_finish_login(tracker, payload)` / `trackers_logout(tracker)` | Accounts | 08 |
| `trackers_sync_now(tracker?)` / `trackers_conflicts()` / `trackers_resolve_conflict(id, choice)` | Sync | 08 |
| `updates_check_app()` | Look for a newer Moonreel now. Answers an `AppUpdate`: the state, the offer and when it was last asked. A build without a key answers with the state `off` | 12 |
| `updates_install_app(confirmed)` | Begin to install the offered version. At its end Moonreel starts again, or the state is `installed` when that would stop something the user has not agreed to. Without `confirmed` it answers `updates.app_busy` while a download or playback would stop. How far it is comes as `updates/app` | 12 |
| `updates_restart_app(confirmed)` | Start again into the installed version. `confirmed` is as above | 12 |
| `updates_cancel_app()` | End the download of it | 12 |
| `updates_skip_app(version)` | "Skip this version" | 12 |

### Events

| Event | Payload | Emitted when |
|---|---|---|
| `moonreel://engine/status` | `EngineStatus` | Pack or mode changes, and after each operation |
| `moonreel://engine/packs` | none | `engine_packs` would answer something else now: a test has begun, or a check, an installation, a test or a removal is over |
| `moonreel://engine/health-banner` | `{ level, code }`, or `null` once it is no longer due | The "source may have changed" heuristic trips or clears |
| `moonreel://player/state` | `PlayerSnapshot` | Any state change; position at most once a second |
| `moonreel://player/skip-offer` | `{ kind, start, end }` | Playback enters a skippable segment |
| `moonreel://player/next-offer` | `{ episode, seconds }` | Auto-next countdown starts |
| `moonreel://downloads/changed` | `{ id, patch }` | Job state or progress (throttled to 2 per second per job; the last state always comes). `patch` holds everything of a job that can change |
| `moonreel://downloads/queue` | `QueueSummary` | Counts, order or the pause of the queue change, and why it paused itself. An ID in `order` that the page does not know is a new job |
| `moonreel://library/changed` | `{ anilist_id }`, null when many shows changed at once | Entry or progress changed (local, imported or from a tracker), or a downloaded file was added or deleted, is gone, is back or has another size |
| `moonreel://app/navigate` | `"downloads"` | A click in the tray or on a notification asks for that screen |
| `moonreel://app/close-requested` | `{ kind: "ask", with_player, has_tray }`, `{ kind: "reword", with_player }`, `{ kind: "withdrawn" }` or `{ kind: "no_tray" }` | The window was asked to close while downloads continue: the question, new words for it when a player comes or goes, that it was decided without an answer, or that there is no tray to go to |
| `moonreel://app/connection` | `{ service, online }`, with `service` `source` or `anilist` | A request to that service got there, or did not. An answer from a cache says nothing |
| `moonreel://trackers/status` | `{ tracker, state, pending, last_error? }` | Sync starts, ends, fails |
| `moonreel://trackers/conflict` | `Conflict` | A conflict needs the user |
| `moonreel://setup/progress` | `{ tool, phase, received, total, error }`, with `phase` `preparing`, `downloading`, `unpacking`, `testing`, and at the end `done`, `failed` or `cancelled`. `error` only with `failed` | An installation goes on or ends |
| `moonreel://updates/app` | `AppUpdate` | Something else is known of a newer Moonreel or of its installation. A page that comes later finds it in `app_bootstrap` |
| `moonreel://updates/available` | `{ kind: "engine", pack, version }` | A newer pack waits for a click |
| `moonreel://updates/messages` | `ProjectMessage[]`: every message that counts now | A new signed list changes them |
| `moonreel://input/mode` | `"pointer" \| "keyboard" \| "controller"` | The host's view of the input mode changes. The page tells pointer and keyboard apart by itself ([14](14-i18n-and-accessibility.md#input-modes)) |
| `moonreel://input/gamepad` | `{ button \| axis, value }` | Gamepad input read by the host |
| `moonreel://notify/toast` | `{ code, params, level }`, `level` being `info`, `success`, `warning` or `danger` | Host-originated toast |

## Images

The WebView never loads remote images directly. Poster and banner URLs from AniList are
fetched by `catalog`, stored in the image cache, and served through a custom protocol:

```
moonreel-img://localhost/cover/<anilist_id>/large
moonreel-img://localhost/cover/<anilist_id>/extra_large
moonreel-img://localhost/banner/<anilist_id>
```

On Windows the same paths are served under `http://moonreel-img.localhost/`. A route holds
an ID and a size and nothing else: the address to fetch comes from the database, and
anything else is answered with 404.

The protocol handler returns the cached file, fetching it first if needed. This keeps the
CSP closed, makes offline browsing work, and prevents the image host from seeing a
WebView user agent.

The browser mode ([19](19-stack.md#running-the-interface-without-the-host)) has no host
to answer `moonreel-img://`. Components therefore never write that URL themselves: one
helper in `src/api/` builds it, and under `VITE_MOCK_IPC` the helper returns fixture
images from `src/api/mocks/`.

## Security model

- **CSP:** `default-src 'self'; img-src 'self' moonreel-img: http://moonreel-img.localhost; style-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost`.
  No remote scripts, fonts or frames. Fonts are bundled. `http://moonreel-img.localhost` is
  the form a custom protocol takes on Windows. Tauri adds nonces to `style-src`, which
  makes browsers ignore `'unsafe-inline'`, so `dangerousDisableAssetCspModification` is
  `["style-src"]`; this shows only in a built app. `devCsp` also allows inline scripts and
  the dev server's socket, for Vite's hot reload.
- **Tauri capabilities:** the main window gets Moonreel's own commands and the minimum
  core permissions (window controls, event listen). `src-tauri/build.rs` lists the commands
  (`AppManifest::commands`), which closes them to every window whose capability does not
  grant `allow-<command>`; without that list Tauri opens every registered command to every
  window. It gets no plugin permission at all:
  no `@tauri-apps/plugin-*` package is installed, and dialogs, updates, notifications and
  opening links or folders are Rust commands ([G44](17-decisions.md)). The `shell` and
  `http` plugins are not in the build. The `fs` plugin's crate is compiled as a part of
  the dialog plugin, but it is not registered and nothing is granted to it
  ([19](19-stack.md#rust)).
- **Untrusted input:** search queries, titles from the source and from AniList, file
  names and tracker responses. Titles and queries reach the shell only as separate
  arguments to the bridge or, in fallback mode, to the script (never interpolated into a
  command string), reach file names only through the
  sanitiser in [06](06-downloads.md#naming), and reach the DOM only as text.
- **Paths:** the only user-chosen paths are the download folder, temp folder, tool and
  player paths, and the files written or read by library export, library import and the
  diagnostics export. All are picked through the OS dialog opened in Rust; no command
  takes a path from the frontend. The frontend refers to files by database ID. Two
  settings are text the user types and are the exception: `players.custom_command` and
  `players.mpv_extra_args` ([09](09-settings.md)). Rust passes them to the player as
  separate arguments and never opens what they name itself.
- **Control sockets** of players lie in a folder that only the user can enter, because
  whoever reaches one can run programs through the player ([05](05-player.md#starting)).
- **Subprocess arguments** are always passed as an argument vector, never through a shell
  string. The only shell Moonreel starts is `sh <bridge> <args…>` in bridge mode or
  `sh <ani-cli> <args…>` in fallback mode, with fixed script paths inside Moonreel's data
  folder.
- **Engine code** is only executed if its SHA-256 matches a signed manifest entry or the list
  compiled into this build, or the user explicitly fetched it as untested ([12](12-updates.md)).
- **Secrets:** tracker tokens in the OS keychain ([07](07-data-and-storage.md#secrets));
  never in the database, logs, diagnostics bundle or events.
- **Deep links** (`moonreel://`) accept exactly the OAuth callback paths in
  [08](08-metadata-and-trackers.md) and are validated against a pending login state;
  anything else is ignored.

## Logging

`tracing` in Rust, written to one file per day in the logs folder, the newest seven kept. Levels:
error, warn, info (default), debug. The level applies to Moonreel's own crates; libraries only log warnings and errors. The log
writer itself shortens URLs and the home folder in every line, whoever wrote it. Every
subprocess start is logged with its argument vector, with URLs truncated to scheme, host and the first path segment so signed stream
URLs never land in logs, and with search queries and show titles replaced by `<query>`
and `<title>` below the debug level. Frontend errors are forwarded to the same log through a
`app_log(level, message)` command. Detail: [10-errors-and-recovery.md](10-errors-and-recovery.md).
