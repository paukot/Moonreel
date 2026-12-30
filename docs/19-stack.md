# 19. Stack

The other documents say what each part of Moonreel does. This one says exactly what it is
built with: every package, the version line, why it was chosen and what was turned down.
It is the only place where package names and versions are decided. If another document
and this one disagree about a library, this one is right.

Versions are the lines that `package.json`, the workspace `Cargo.toml` and
`rust-toolchain.toml` hold; the exact versions are in the two lock files. They were the
newest stable releases on the npm and crates.io registries on 2026-12-25, and are not a
promise that nothing newer exists.

## How to read the tables

| Word | Meaning |
|---|---|
| **Fixed** | Part of the design. Changing it needs a new entry in [17](17-decisions.md) |
| **Default** | The pick to start with. The builder may swap it for an equivalent and note why in the pull request |
| **Checked** | Its API was read in current documentation while this document was written (the list is at the end). Everything else was checked for version, licence and upkeep only |

One rule outranks every row:

**Look the API up before using it.** Versions here are newer than most written material
about them. Use the live documentation tool (Context7) with the version from the lock
file, not memory and not a skill's examples.

## Toolchain

| Tool | Pin | Where it is pinned | Note |
|---|---|---|---|
| Rust | 1.101.0 | `rust-toolchain.toml`, with `rustfmt` and `clippy`, `profile = "minimal"` | The highest declared minimum among the crates below is 1.94; `cargo-deny` 0.22 needs 1.95 when built from source. Bumped by hand in its own commit, never as a side effect |
| Rust edition | 2024, resolver 3 | Workspace `Cargo.toml` | |
| Node.js | 26 | `.nvmrc`; `engines.node >= 26` | The newest long-term line ([G54](17-decisions.md)). The file stops a version manager from guessing |
| npm | The one shipped with Node 26 | `package-lock.json` committed | npm only: no pnpm, yarn or bun |
| TypeScript | `~7.1.2` | `package.json` | `strict`, checked with `tsc -b` |
| Tauri | 2.13 line | `Cargo.toml`, `package.json` | Tauri 3 exists only as an alpha (3.0.0-alpha.7, 2026-12-13). It is on the [watch list](#watch-list), not in the plan |

## Frontend

Runtime packages, the `dependencies` of `package.json`:

| Package | Version | Role | Status | Why this one, and what was turned down |
|---|---|---|---|---|
| `react`, `react-dom` | `^19.3` | UI | Fixed | |
| `react-router` | `^8.5` | Routes, history, back and forward | Fixed, **checked** | **Data mode** with `createHashRouter` (from `react-router`), created once outside the React tree and handed to `<RouterProvider>` (from `react-router/dom`). `react-router-dom` is never installed. Hash history works under Tauri's custom protocol without a server fallback. Framework mode, server rendering and route loaders are not used: data comes from TanStack Query. Turned down: TanStack Router (typed search parameters are attractive, but it adds a code generator for ten routes); no router at all (Moonreel needs a history stack, a Back button for the controller, route parameters and deep links) |
| `@tanstack/react-query` | `^5.108` | Cache for everything read from the host | Fixed | Query keys mirror command names. Host events invalidate queries. `networkMode` is `'always'` for queries and mutations: the host is local, and the default would pause them when the machine is offline |
| `@tanstack/react-virtual` | `^3.15` | Long lists and poster grids | Fixed, **checked** | |
| `zustand` | `^5.1` | Small UI stores (input mode, the mirror of the playback session). Toasts live in Base UI's toast manager | Default, **checked** | One store per feature. Server data never lives here |
| `i18next`, `react-i18next` | `^27.2`, `^18.0` | Translations | Fixed | [14](14-i18n-and-accessibility.md). Keys are typed through the resource type declaration. Namespaces load through a few-line backend of the project's own over `import.meta.glob`, so no loader package is needed |
| `@base-ui/react` | `^1.10` | Unstyled, accessible building blocks for Button, Input, Select, Menu, Switch, Checkbox, Radio, Slider, Tabs, Dialog, Toast, Tooltip, Progress, Meter, Avatar, Toggle group, Popover, Combobox and Scroll area. The drawer is its Dialog at the edge of the window: its Drawer adds only swiping. Base UI has no part for Banner, Spinner, Skeleton, the top bar item, the hint bar or the empty state, nor for a button's loading state or the seek bar's buffered range: those are built by hand in `src/components/ui/` | Fixed, **checked** | [D16](17-decisions.md). Imported per component (`@base-ui/react/dialog`). It ships no styles, takes `className` on every part, and exposes state as `data-*` attributes (`data-highlighted`, `data-starting-style`, `data-ending-style`), so enter and exit motion stays plain CSS transitions, as `DESIGN.md` requires. Turned down: writing every primitive by hand (focus traps, typeahead and screen-reader behaviour are where hand-written dialogs and menus go wrong, and Moonreel promises WCAG 2.2 AA); Radix (same shape, slower upkeep); React Aria Components (the most thorough, but its own focus and press handling is the hardest to combine with the spatial navigation in `src/nav/`) |
| `class-variance-authority`, `clsx`, `tailwind-merge` | `^0.7.1`, `^2.1.1`, `^3.7` | Variants and the `cn()` helper | Fixed | The first two have had no release since 2024; they are small, finished helpers, so that is accepted |
| `lucide-react` | `^1.96` | Icons | Default | ISC. Imported one icon at a time |
| `@fontsource-variable/manrope` | `^6.0` | The interface font, bundled | Fixed | OFL-1.1. No font is ever fetched from the network |
| `@tauri-apps/api` | `^2.13` | `invoke`, events, window | Fixed | **No `@tauri-apps/plugin-*` package is installed.** Dialogs, updates, notifications and links are driven from Rust commands, so the WebView needs no plugin permissions ([G44](17-decisions.md)) |

Development packages, its `devDependencies`:

| Package | Version | Role | Status | Note |
|---|---|---|---|---|
| `vite`, `@vitejs/plugin-react` | `^8.4`, `^6.4` | Build and dev server | Fixed | Builds for Safari 16.4, which is what WebKitGTK 2.40 calls itself, the oldest one the packages run on. React, the router, Base UI and the other libraries that load at the start are files of their own |
| `tailwindcss`, `@tailwindcss/vite` | `~4.3.5` | Styling | Fixed | Tokens come from the generated theme ([18](18-design-workflow.md#the-generated-theme)). No CSS-in-JS |
| `vitest` | `^5.1` | Unit and component tests | Fixed | |
| `jsdom` | `^31.3` | Test DOM | Fixed | |
| `@testing-library/react`, `@testing-library/dom`, `@testing-library/user-event` | `^16.3`, `^10.4`, `^14.6` | Component tests through the accessibility tree | Fixed | `@testing-library/dom` is a required peer of the other two. `@testing-library/jest-dom` is not installed |
| `@types/react`, `@types/react-dom`, `@types/node` | match React 19 and Node 26 | Type declarations | Fixed | |
| `axe-core` | `^4.14` | Accessibility checks inside component tests | Fixed | Called directly from a small helper, with the `color-contrast` rule off: it cannot be computed in jsdom, and contrast is covered by the design checks. The usual wrapper (`vitest-axe`) has had no stable release since 2022. MPL-2.0, development only |
| `oxlint`, `oxlint-tsgolint` | `^1.99`, `~7.1.2000` | Lint, including type-aware rules | Fixed | The two packages are versioned apart: tsgolint's number follows the TypeScript line it is built on |
| `prettier`, `prettier-plugin-tailwindcss` | `^3.10`, `^0.8` | Formatting for TypeScript, CSS, JSON and Markdown; class order | Default | Not run over `docs/`, `skills/` and `DESIGN.md`: it pads their long table cells until nobody can read them. A new codebase written mostly by agents has no "surrounding code" to match, so the format is fixed by a tool from the first commit ([G45](17-decisions.md)). On Tailwind 4 the plugin has to be told the stylesheet (`tailwindStylesheet`), or Moonreel's own tokens are unknown to it |
| `@tauri-apps/cli` | `^2.13` | `tauri dev`, `tauri build` | Fixed | |
| `@google/design.md` | `~0.5.0` | `design:lint` | Default | Alpha, so held to its minor version. It lints only; the theme export is the project's own script ([18](18-design-workflow.md#from-designmd-to-code)). Its package states no licence ([13](13-legal-and-distribution.md#licence-exceptions)) |
| `yaml` | `^2.9` | Reads the front matter of `DESIGN.md` in the design scripts | Default | ISC, no dependencies |

Deliberately absent: a component workshop (Storybook, Ladle), because the gallery is a
route in the app ([15](15-testing.md)); an animation library; a form library; a date
library (`Intl` is enough); any HTTP client, because the WebView makes no network calls; a
WebDriver client and `tauri-driver`, because the end-to-end scripts speak to `WebKitWebDriver` with
`fetch` ([S23](appendix-b-open-spikes.md#s23-end-to-end-driver)). Those runs need programs of the system
instead ([15](15-testing.md#the-flows)).

## Rust

Workspace dependencies. Crate versions are written as `major.minor`.

| Crate | Version | Used by | Status | Note |
|---|---|---|---|---|
| `tauri`, `tauri-build` | 2.13, 2.8 | host | Fixed | The host still switches the features `tray-icon` and `linux-ksni` on, and no code uses them: Moonreel has no tray |
| `tokio` | 1.55 | all | Fixed | |
| `tokio-util` | 0.7 | tools, player, updates | Fixed | Cancellation tokens, and tasks that end when their handle is dropped |
| `serde`, `serde_json` | 1.0 | all | Fixed | |
| `thiserror` | 2.0 | all | Fixed | One error enum per crate ([03](03-architecture.md)) |
| `async-trait` | 0.1 | library, player, trackers, host | Fixed | For traits used as `dyn` (`PlayerPort`, `Tracker`) |
| `tracing`, `tracing-subscriber`, `tracing-appender` | 0.1, 0.3, 0.2 | all, host | Fixed, **checked** | The appender rotates by time only, so logs are one file per day ([10](10-errors-and-recovery.md#logs)) |
| `sqlx` | 0.9 | storage | Fixed | [D15](17-decisions.md). `default-features = false`, features `sqlite-bundled`, `runtime-tokio`, `derive` (feature names read from the registry). `sqlite-bundled` compiles SQLite in and, unlike the wider `sqlite` feature, leaves run-time extension loading out. `derive` gives `#[derive(sqlx::FromRow)]` for row types. Queries use the runtime functions (`sqlx::query`, `query_as`, `query_scalar`), not the compile-time macros, so no database is needed to build. Migrations are run by Moonreel's own runner over `PRAGMA user_version` ([07](07-data-and-storage.md#migrations)), so sqlx's `migrate` and `macros` features stay off. Migration files are run with `sqlx::raw_sql` inside a transaction. In 0.9 SQL text must be a static string or be wrapped in `AssertSqlSafe`; the only such case is setting `PRAGMA user_version`, with a number the runner owns. Turned down: `rusqlite` (simpler and synchronous, but every call would need a blocking thread) |
| `reqwest` | 0.13 | common (the one client, with the host allow-list of [15](15-testing.md#network-allow-list)); catalog, trackers, updates and the host call it | Fixed | `default-features = false`, features `json`, `query`, `form`, `rustls`, `stream`, `socks`. One TLS stack, no system OpenSSL, which matters inside the AppImage. The crypto provider is aws-lc-rs ([G52](17-decisions.md)), which the `rustls` feature brings: it is the only one compiled in, so nothing is installed at start-up, `rustls` is not a direct dependency, and the post-quantum key exchange X25519MLKEM768 is offered first. It builds C code ([11](11-platforms-and-packaging.md#build)). `Cargo.lock` also lists ring and quinn, as optional dependencies that are never built; `cargo tree -i ring --target all` must find nothing. Certificates are checked against the system's own store. `socks` serves the `network.proxy` setting ([09](09-settings.md#advanced)) |
| `url`, `semver`, `jiff` | 2.5, 1.0, 1.1 | several | Fixed | `jiff` with `default-features = false`, features `std`, `tz-system`, `tzdb-zoneinfo` (the time zone data of the system). `chrono` is turned down: RustSec marks it unmaintained ([G55](17-decisions.md)) |
| `image` | 0.25 | catalog (the narrower pictures of the cache) | Default, **checked** | `default-features = false`, features `gif`, `jpeg`, `png`, `webp`: the formats a picture is accepted in, without AVIF, whose decoder is a C library. It brings 12 crates, MIT, Apache-2.0 or Zlib ([G86](17-decisions.md)). `fast_image_resize` would be one more crate for a step that runs once for each picture; `jpeg-encoder` is under the IJG licence, which is not on the list |
| `sha2`, `hex` | 0.11, 0.4 | catalog (the file names of cached pictures), common (`hex`, random identifiers); host tests | Fixed | `hex` has had no release since 2021; it is a finished crate, so that is accepted |
| `minisign-verify` | 0.3 | host, at build time and in tests | Fixed | Verification only: the build reads the updater's public key with it, so that a broken one fails the build. The AppImage is signed by the job `sign` with Tauri's command ([12](12-updates.md#keys)) |
| `base64` | 0.23 | host, at build time; trackers | Fixed | Trackers reads with it when AniList's token ends. The host reads the updater's public key, a whole key file in base64, so that a build with a broken one fails. The updater plugin brings the same version |
| `keyring` | 3.6 | trackers | Fixed, **checked** | Features `async-secret-service`, `crypto-rust`, `async-io` (pure Rust crypto over `zbus`, no `openssl-sys` or `libdbus`). It brings `zbus` 4. The fallback to a file with mode `0600` when the keychain fails is Moonreel's own code ([S15](appendix-b-open-spikes.md#s15-keychain-on-steam-deck)) |
| `process-wrap` | 11.1 | tools | Fixed | Features `tokio1`, `process-group`, `kill-on-drop`. Every program Moonreel starts goes through the one `Processes` of `crates/tools`; the player crate uses that, not this crate. A timeout calls `kill()` on the wrapped child, which kills the process group. Dropping the child kills only the group's leader, so timeout and shutdown paths call `kill()` themselves. Replaces `command-group`, which has had no release since 2023 |
| `which` | 8.0 | tools | Fixed | Finding programs on `PATH` |
| `zip` | 9.10 | host | Default, **checked** | The host writes the diagnostics bundle with it. `default-features = false` and `deflate-flate2`: its default set pulls in bzip2, whose licence is not on the allowed list. Not below 9.0.5, which fixed what a crafted archive could do. |
| `libmpv2` | 7.0 | player | Fixed, **checked** | Feature `render` for the in-window back end. The crate links libmpv at build time and bundles nothing: every build machine needs the libmpv link library, and a missing library at run time is prevented by packaging, not by the start-up check. LGPL-2.1, compatible with GPL-3.0-or-later |
| `souvlaki` | 0.9 | player | Fixed | OS media keys and now-playing data. `default-features = false`, feature `use_zbus`, the D-Bus library the single-instance plugin already brings |
| `zbus` | 5.19 | player and host | Default, **checked** | Asking for the session bus before `souvlaki` is started, and in the host asking `org.freedesktop.ScreenSaver` to keep the screen awake during playback. `default-features = false`, features `async-io` and `blocking-api`. Its `tokio` feature must stay off for the whole build: `souvlaki` runs zbus on a thread of its own with no Tokio runtime. The lock file holds three versions of it: 4 below `keyring`, 5 here, 6 below the notification plugin |
| `open` | 5.4 | host | Default, **checked** | Opening a web page, later a folder, in the OS. `tauri-plugin-opener` was turned down: it starts the launchers with the app's own environment, and a program of the user's gets theirs ([03](03-architecture.md#process-and-threading-model)) |
| `gilrs` | 0.11 | host | Fixed | Gamepads ([14](14-i18n-and-accessibility.md)) |
| `webkit2gtk` | 3.1, feature `v2_20` | host | Default, **checked** | Hearing that the process that draws the page has died, saying how much it may keep in memory (G87), and reaching the page's own widget for the video surface, through the webview Tauri hands over (`with_webview`). The crate is linked through Tauri already |
| `gtk`, `gdk`, `glib` | 0.19, 0.19, 0.22 | host | Default | The video surface of the in-window player: a `GtkGLArea` under the page ([05](05-player.md)). At the versions Tauri links already |
| `libc` | 0.2 | player, host | Default | `setlocale` before libmpv starts, which demands the C numeric locale; `dlopen` in the host to find the OpenGL functions libmpv draws with |
| `gio` | 0.22 | host | Default, **checked** | Asking the file manager over D-Bus to show a file. Nothing is ever moved to the trash ([G70](17-decisions.md)). The library is linked and the crate built through Tauri already |
| `strsim`, `unicode-normalization` | 0.11, 0.1 | library | Fixed, **checked** | Title matching ([04](04-local-library.md#4-match)). `strsim` only says how alike two words are (`normalized_damerau_levenshtein`). It has no token-set ratio: the score of a whole title is Moonreel's own. `unicode-normalization` gives the Unicode forms, also for file names |
| `notify` | 8.2 | library | Default, **checked** | Strictly read-only recursive filesystem watcher (`default-features = false`, CC0-1.0) for detecting new or removed video/subtitle files in configured library roots ([04](04-local-library.md)) |
| `ts-rs` | 12.0 | every crate with types that cross IPC | Fixed, **checked** | [D17](17-decisions.md). See [Typed IPC](#typed-ipc) |

The rate limiter of AniList and MyAnimeList (`crates/common`) is written by hand on Tokio's clock and takes no crate. `governor`
was turned down: the limiter needs two priorities and a full stop for as long as a 429
says.

Tauri plugins (crates only):

| Plugin | Version | Why |
|---|---|---|
| `tauri-plugin-single-instance` | 2.5, no features | Registered first. A second start hands its arguments to the running app, which is how a `moonreel://` link reaches it. `tauri-plugin-deep-link` is left out for that reason ([S16](appendix-b-open-spikes.md#s16-deep-links-and-single-instance)) (**checked**) |
| `tauri-plugin-updater` | `~2.14`, optional behind `managed-downloads` | Fetching a new version of the app and checking its signature ([12](12-updates.md#the-app)), and nothing else: Moonreel looks for versions and replaces the file itself. `default-features = false` and no features (**checked**; `deny.toml` bans ring). Held to its minor version, because `configure_client`, which hands it the rules of our client, may change in another one, says its source. The default `rustls-tls` brings ring back; without it the plugin shares the `reqwest` above and so its TLS. The default `system-proxy` would also switch system proxies on for Moonreel's own client, and the default `zip` only serves compressed bundles in the Tauri 1 format. The restart afterwards is Moonreel's own ([03](03-architecture.md#process-and-threading-model)); the process plugin is not used, because it only exposes commands to the page |
| `tauri-plugin-dialog` | 2.9 | Folder and file pickers, opened from Rust with the callback calls (`save_file`, `pick_file`), not the `blocking_` ones, which would hold a runtime thread. Default feature `gtk3`. It brings `rfd` and the `tauri-plugin-fs` crate, which is not registered (**checked**) |
| `tauri-plugin-notification` | 2.8 | A new episode airs, new files were found in the library. Shown and heard from Rust only. `on_action` reports a click, and `on_close` the end of one. It brings `notify-rust` 4.19, and with it another `zbus` (6): `cargo-deny` warns about a duplicate and does not fail (**checked**) |
| `tauri-plugin-window-state` | 2.5 | Remember window size and position |

Development and test crates: `wiremock` 0.6 (fake HTTP servers), `minisign` 0.11 (signs
what a test of the updates has checked, with keys made in the test; behind the feature
`test-support` of `crates/updates`, never in the app), `insta` 1.49 (two snapshots of the
command line mpv is started with), `tempfile` 3.27 (`crates/catalog` and `crates/storage`
also need it in the app, for writing a picture and an export in one step). Tools installed
in CI: `cargo-nextest` 0.9.154 and `cargo-deny` 0.22.3.

Workspace lint rules, set once in `[workspace.lints]`:

- `unsafe_code = "deny"`. It is allowed back, with a comment saying why, only in
  `crates/player/src/embedded/`, in the window glue (`src-tauri/src/video_surface.rs`) and in
  `src-tauri/src/memory.rs`.
- Clippy: `unwrap_used`, `expect_used`, `panic`, `dbg_macro` and `print_stdout` are
  denied outside tests. The lints alone also fire in test code, so the root `clippy.toml`
  sets the matching `allow-…-in-tests` keys. They reach only `#[test]` functions: a file in
  `tests/` with helper functions allows the lints at its top.
- Every crate has `[lints] workspace = true`.

## Typed IPC

Both the list of command names and the payload types are generated, so a changed Rust
struct breaks the TypeScript build.

1. Every type that crosses IPC (arguments, results, event payloads, `CommandError`)
   derives `serde` traits and `ts_rs::TS` with `#[ts(export)]`. Optional fields are marked
   optional for both serde and ts-rs, so TypeScript sees `field?: T`. Exported type names
   are unique across the workspace.
2. `.cargo/config.toml` sets `TS_RS_EXPORT_DIR` to `src/api/bindings` (relative) and
   `TS_RS_LARGE_INT` to `number`. Times are Unix seconds, which fit.
3. `npm run gen:types` runs the export tests (`cargo test --workspace --lib --locked
   export_bindings`). The files
   are committed. CI regenerates them and fails on a difference.
4. `npm run gen:commands` reads `tauri::generate_handler![…]` and writes
   `src/api/commands.generated.ts`. A Rust test asserts that it is current, and that
   `src-tauri/build.rs` and the main window's capability name the same commands.
5. `src/api/commands/<module>.ts` holds one hand-written wrapper per command, typed with
   the generated types. A type-level check (`satisfies Record<CommandName, …>`) fails the
   build when a command has no wrapper or a wrapper has no command. The same holds for the
   fixtures in `src/api/mocks/`: a command without one fails the build.
6. `npm run gen:commands` also writes `src/api/events.generated.ts`, from the
   `const …_EVENT: &str` lines of the Rust code. The payload of each event is a generated
   type, assigned to its name by hand in `src/api/events.ts`; the type check fails when an
   event has none.

Turned down: `tauri-specta`, which would generate the wrappers too. Its version 2 is
still a release candidate (2.0.0-rc.30 on 2026-12-09; the last stable release, 1.0.2, is
from 2023), and the IPC contract is not the place for an API that still changes between
candidates ([D17](17-decisions.md)).

## Running the interface without the host

`npm run dev:mock` serves the frontend in an ordinary browser with a mock transport
behind `src/api/`. It is built on `mockIPC` with its `shouldMockEvents` option, and
`mockWindows`, from `@tauri-apps/api/mocks` (**checked**), and answers every command from
fixture files in `src/api/mocks/`. Images come from fixtures too
([03](03-architecture.md#images)).

- It is how an agent, a design review or a contributor without the system packages sees
  every screen and state. `?mock=` before the route picks named states, several joined by
  commas (`/?mock=limited#/search?q=a`): the names are in
  `src/api/mocks/scenarios.ts`, and the screen tests use the same ones.
- The same fixtures feed component tests, so a screen and its test cannot drift apart.
- It is chosen by `import.meta.env.DEV && import.meta.env.VITE_MOCK_IPC === '1'`. The
  variable is set only in `.env.mock`, which `dev:mock` loads (`vite --mode mock`), so the
  script works in every shell. The mock transport and the fixtures are loaded through a
  dynamic `import()` inside that branch, so a release build drops them. A test asserts
  that no fixture ends up in `dist/`.

## Checks before a change is done

Each is run once, after the last edit, for the areas the change touched.

| Changed | Run |
|---|---|
| Rust | `cargo fmt --all`, then `cargo clippy --workspace --all-targets --all-features -- -D warnings`, then the affected tests; the whole workspace with `cargo nextest run --workspace --all-features` |
| `src-tauri/` | Also `cargo nextest run -p moonreel-desktop`: without features, which `--all-features` cannot test ([15](15-testing.md#end-to-end)). `cargo clippy -p moonreel-desktop --all-targets --no-default-features -- -D warnings` after a change to the app's own update, the one thing that build leaves out |
| Types that cross IPC, or a command | `npm run gen:types`, `npm run gen:commands` |
| `src/`, scripts, frontend configuration | `npm run lint`, `npm run typecheck`, `npm test`, `npm run format:check`, and `npm run build` with `npm run size:check` after it |
| `scripts/e2e*` | `npm run e2e:build`, `npm run e2e` ([15](15-testing.md#the-flows)) |
| `scripts/perf.mjs`, `scripts/e2e-driver.mjs`, or what makes a start, a scroll or the memory different | `npm run perf:build`, `npm run perf` ([15](15-testing.md#performance-checks)) |
| `src/locales/` | `npm run i18n:check` |
| `DESIGN.md` | `npm run design:lint`, `npm run design:check`, `npm run design:contrast` ([18](18-design-workflow.md)) |
| `skills/` or `skills-lock.json` | `npm run skills:check` |
| A dependency | `cargo deny check`, `npm run licenses:check`, `npm run notices` |
| A new source file | `npm run spdx:check`: the licence line of [13](13-legal-and-distribution.md#licence) |

### Limits on size

`scripts/size-check.mjs` looks at `dist/` and fails when a file is over its limit
([G85](17-decisions.md)). Sizes are uncompressed, since the app reads the files from its own
binary: what counts is how much the web view has to parse.

| File | Limit |
|---|---|
| The entry script, the one `index.html` names | 450 kB |
| Any other script | 250 kB |
| A style sheet | 100 kB |

It also prints what the start loads in all, the libraries included. That number has no limit. A
file that outgrows its own is split along what it holds, in `codeSplitting` of `vite.config.ts`
or with an `import()`; the limit is not raised.

## Dependencies and the supply chain

- **Lock files are committed** and honoured: `cargo … --locked`, `npm ci`.
- **Licences.** `cargo deny check` and `npm run licenses:check` allow only licences
  compatible with GPL-3.0-or-later: MIT, Apache-2.0 (also with the LLVM exception),
  BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, MPL-2.0, LGPL-2.1, CC0-1.0,
  Unlicense, and OFL-1.1 for fonts. Five npm packages stand outside that list and were
  approved by name: two under BlueOak-1.0.0 (below Tailwind's Vite plugin and jsdom),
  `tslib` under 0BSD, `@google/design.md`, whose package states no licence, and `format`
  below it ([13](13-legal-and-distribution.md#licence-exceptions)). Anything else stops the build
  until 13 has an answer. The npm check is the project's own `scripts/licenses-check.mjs`,
  with named exceptions; `deny.toml` skips Moonreel's own unpublished crates.
  The two judge declarations only. The texts that have to travel with a built app are
  collected by `scripts/third-party.mjs` (`npm run notices`,
  [13](13-legal-and-distribution.md#third-party-components)).
- **What the Linux packages are made with.** The build image pins its base by digest, and
  Node and rustup by checksum (`packaging/Containerfile`); its system packages are those of
  Debian 12 at most a day before the build (`--cache-ttl`). Tauri's bundler downloads `AppRun`, `linuxdeploy`, the AppImage
  plugin of `linuxdeploy` and the AppImage runtime without checking them, the plugin from a
  release that moves. `packaging/appimage/fetch-tools.sh` puts them there first, by
  checksum, and refuses any other file afterwards. Its list belongs to the locked version of
  `@tauri-apps/cli`: whoever upgrades that looks at it.
- **One TLS stack.** `cargo-deny` bans `openssl-sys` and `native-tls`. `deny.toml` names
  the one target that is shipped, so crates for other platforms are not checked.
- **Sources.** Crates come from crates.io only; no Git dependencies.
- **Advisories.** `cargo deny check advisories` and `npm audit --omit=dev` run in CI.
  An exception stands in `deny.toml` with its reason, and the check fails once nothing
  needs it any more. There are three, all for the `zbus` 4 that `keyring` 3
  brings (RUSTSEC-2026-0724, 0740 and 0741): a local program can cut it off or use up memory.
  They go with that version of `keyring`.
- **Updates.** Dependabot opens grouped weekly pull requests for cargo, npm and GitHub
  Actions. The Rust toolchain is bumped by hand.
- **CI.** Actions are pinned by commit, each job states its `permissions`, and the
  release job runs in a protected environment ([12](12-updates.md#keys)).
- **Adding or upgrading a dependency** follows the `dependency-change` skill: licence,
  upkeep, a look at the live documentation, then this document.
- **Skills are dependencies too.** They are pinned and checked the same way
  ([Agent skills](#agent-skills)).

## Agent skills

Skills are part of the stack: an agent follows them the way a build follows a
configuration file ([D18](17-decisions.md)).

- **Project skills** live in `skills/<area>/<name>/SKILL.md` and are committed. There are
  six: `backend/rust-host-work`, `backend/tauri-ipc-feature`, `design/moonreel-ui`,
  `frontend/frontend-screen`, `quality/dependency-change` and `quality/i18n-strings`.
- **Pinned skills** from outside are listed in `skills-lock.json` with their source,
  their commit and one hash over the path and content of every file. Their content is not committed.
  There are seven: `break-ui`, `deslop-ui`, `github-actions-hardening`, `react-router`,
  `review-animations`, `rust-best-practices` and `vercel-composition-patterns`.
- `node scripts/skills.mjs install` restores missing pinned skills with the `skills` tool
  (pinned at 1.9.0; the newest is 1.12.2, which renames
  the restore command, so a bump needs a change in the script; telemetry off; lock file
  frozen) and links every skill into `.agents/skills/` and `.claude/skills/`, which Git ignores.
  It also writes `CLAUDE.md`, a one-line pointer to `AGENTS.md`, when that file is missing.
- **Git tracks no other agent file** (decided on 2026-12-26): only `AGENTS.md`, `skills/` and
  `skills-lock.json`. `.gitignore` ignores every hidden folder except `.github/`,
  `.cargo/` and `.config/` (the test runner's profile), so a new agent tool's folder is ignored without a new rule. A tool that needs
  another hidden folder committed adds it there by name.
- `node scripts/skills.mjs check` works offline. It fails when a skill is missing, when a
  skill folder is in neither `skills/` nor the lock file, when a link points at the wrong
  place, when a pinned skill is not tied to a full commit, and when a pinned skill differs
  from the hash in the lock file. To restore a changed one, delete its folder and run
  install.

Adding or updating a pinned skill ([G49](17-decisions.md), and the `dependency-change`
skill):

1. Read every file of the skill at the commit to be pinned. Turn it down for any reason
   listed in D18.
2. Install from that commit, not from the default branch:
   `DISABLE_TELEMETRY=1 npx --yes skills@1.9.0 add https://github.com/<account>/<repo>/tree/<commit> -s <skill> -a claude-code -a antigravity -y`
3. Write down in D18 what it is for and where it does not apply.
4. Run `node scripts/skills.mjs check`.

The script has no dependencies, so it runs on a fresh clone before `npm ci`. It is also
`npm run skills:check` and `npm run skills:install`.

## What checking the registries changed

| Found | Consequence |
|---|---|
| `tauri-specta` 2 is still a release candidate; its last stable release is from 2023 | Generated types with `ts-rs`, hand-written wrappers |
| `vitest-axe` has had no stable release since 2022 | `axe-core` used directly |
| `command-group` has had no release since 2023 | `process-wrap` |
| Ladle is a year without a release; Storybook is large for one app | The gallery stays a route in the app |
| `tracing-appender` cannot rotate by size | Logs are daily files, seven kept, instead of "5 files of 2 MB" |
| `libmpv2` is maintained (7.0.1, 2026-11) and LGPL-2.1 | The open licence question in [13](13-legal-and-distribution.md) is closed |
| Tauri 3 is in alpha | Stay on 2; revisit after 1.0 |
| The DESIGN.md tool is on npm as `@google/design.md` (0.5.0) | Used for `design:lint` only; the theme export is the project's own script (S17) |

## Watch list

Looked at again at the start of each stage of the [roadmap](16-roadmap.md):

- Tauri 3 reaching a stable release.
- `tauri-specta` 2.0 leaving release-candidate status (it would replace step 5 above).
- `keyring` 5 (alpha on 2026-12-24).
- `oxfmt` reaching 1.0 (it would replace Prettier and keep lint and format in one tool).
- The React Compiler, once its version without Babel is stable. The one built into
  `@vitejs/plugin-react` 6.4 (`compiler: true`) is marked experimental; the stable one is a
  Babel plugin, which would bring Babel and two more packages back into every build. It leaves out
  components that use `@tanstack/react-virtual`, which are the lists it would help most.

Last looked at the React Compiler on 2026-12-30, in the documentation only, and at the others
on 2026-12-26: Tauri 3 is at 3.0.0-alpha.7, `tauri-specta` 2 is still a release
candidate (rc.30), `keyring` 5 is still an alpha, `oxfmt` is at 0.84 and the React
Compiler's Babel plugin has a 1.0.0. Nothing here changes a choice.

## What "checked" covered

Read in current documentation on 2026-12-25: React Router's data-mode routers
(`createHashRouter`, `createMemoryRouter`, `RouterProvider`); Base UI's package name,
per-component imports and Tailwind styling through `className` and `data-*` attributes;
Tauri 2's single-instance plugin and `mockIPC`; `ts-rs` export settings; `tracing-appender` rotation and
`max_log_files`. Feature names for `reqwest`, `process-wrap` and `libmpv2` were read
from the registry. The skills commands in [Agent skills](#agent-skills) were run on
2026-12-25.

Read in Tauri 2.13's source on 2026-12-26, then compiled: the asynchronous URI scheme
protocol. Read in current documentation on the same day, then compiled: `jiff` 1.1's
features and `ZonedDateTime::now`. Read in current documentation on the same day, then
compiled: the file dialog builder of `tauri-plugin-dialog` 2.9.

Read in the source of `tauri-plugin-notification` 2.8.1 on 2026-12-27, then compiled: showing,
`on_action` and `on_close`, and of `webkit2gtk` 3.1: `connect_web_process_terminated`. Read in
WebKitGTK's documentation on 2026-12-30, then compiled and measured: `set_cache_model`.

Read on 2026-12-26, then compiled and tested: `ts-rs` 12 (documentation and source), the TLS
features of `reqwest` 0.13 and `rustls` 0.23 (documentation and source), Tauri's
event mocking (source of `@tauri-apps/api`), TanStack Query's `networkMode` and `retry`,
and Vite's modes. TanStack Query's `query` (which replaces `fetchQuery` and
`ensureQueryData`) and query cancellation, TanStack Virtual's `useVirtualizer`,
Zustand's store and `getInitialState`, and Base UI's Slider, Popover, Radio Group and
Checkbox were read and compiled on the same day. Read on 2026-12-26, then compiled and tested: `strsim` 0.11's
`normalized_damerau_levenshtein` and `unicode-normalization` 0.1's trait. Read on 2026-12-26, then compiled: `open` 5.4's
`commands` and `that_detached` (from its source), and Base UI's Tabs and Autocomplete. Read in the source on 2026-12-27, then compiled and
tested: `zip` 9.10. Read on 2026-12-30, then compiled and tested: `image` 0.25's
`ImageReader`, `Limits` and `JpegEncoder`. Apart from what the lock
files hold, nothing here has been compiled or
run.
