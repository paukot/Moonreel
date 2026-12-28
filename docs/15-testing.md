> **2026-12-28 Local-Library Pivot:** `engine/` shell-fixture tests, `e2e-pack` and the
> live source canary are retired. Automated tests cover `crates/library` (filename/folder
> parser, read-only scanner, `wiremock` AniList matcher), `crates/catalog`,
> `crates/player` (local-file `mpv`/launch-only tests), `crates/storage` migrations, and
> frontend screen tests with mock IPC fixtures.

# 15. Test strategy

What must be tested, how, and what cannot be automated. Conventions: Rust tests in each crate's `tests/` folder or a `_test.rs`
companion file, never inline modules; frontend tests beside their source as
`*.test.ts(x)`; no Python.

## Principles

1. **Everything that talks to the outside is behind a seam that a test can replace:**
   the engine's shell, the player's control socket, the download tools, every HTTP
   service, the clock, the file system root.
2. **Automated tests never touch the source site, AniList, a tracker or AniSkip.** They
   run offline. The one live check is run by hand
   ([G13](17-decisions.md)).
3. **Rules that are written as tables in these documents are tested as tables:** resume
   and watched rules, sync decisions, quality choice, file-name sanitising, error
   mapping.
4. **The scripts Moonreel owns are code:** the bridge and the menu stand-ins get static
   checks and real runs under every supported shell.

## Layers

| Layer | Tool | Runs in CI |
|---|---|---|
| Rust unit and integration tests | `cargo nextest` | Yes |
| Shell checks for the bridge and stand-ins | `sh -n`, ShellCheck, runs under each shell | Yes |
| Frontend unit and component tests | Vitest, Testing Library, axe | Yes |
| Static checks | `cargo fmt --check`, `cargo clippy -D warnings`, oxlint, `tsc`, `npm run format:check`, `npm run i18n:check`, DESIGN.md lint and `npm run design:check`, generated IPC types and command names unchanged, `cargo deny check`, `npm run licenses:check`, `npm run skills:check` ([19](19-stack.md#checks-before-a-change-is-done)) | Yes |
| End-to-end on a built app | `scripts/e2e.mjs`, with `WebKitWebDriver` | Linux |
| Live engine check | `npm run canary` | **No.** By hand only |
| Manual release checklist | People | Per release |

## Engine fixtures

All in `engine/fixtures/`. Three kinds, from cheapest to most faithful.

**1. Recorded outputs.** Text files captured from each supported ani-cli version:

```
engine/fixtures/outputs/5.2.4/
  bridge-search-ok.tsv          what the bridge prints, one file per operation
  bridge-links-ok.tsv  bridge-links-dub.tsv  bridge-links-absent.tsv  …
  fallback-search-capture.txt   what the menu stand-in captures
  fallback-debug-links.txt      the "All links:" block from the debug player
  fallback-history.txt          the history line
  stderr-fallback-search.txt    what a run printed on standard error  …
```

Parsers are tested against every file, including cut-off output, wrong record counts,
titles containing tabs and quotes, empty MAL IDs, fractional episodes, a stream URL
containing `|` or `>`, CRLF line endings, and 2 MB of noise.

Captured files hold stream URLs and titles. Before a capture is committed, URLs are
rewritten to `https://example.invalid/…` with the same shape, so the repository carries
no working links.

**2. A fake ani-cli.** `engine/fixtures/fake-ani-cli/<scenario>/ani-cli`: small scripts
with the same structure the bridge depends on (a `version_number` line, functions with
the provider's names and a `dep_ch_failover` above the `# MAIN` marker; the
`miruro_base`, `agent` and `curl_exe` lines below it) that print
canned data and never use the network. Scenarios: `ok`, `no-results`, `cloudflare`,
`renamed-function` (must produce exit 70), `no-marker` (70), `missing-curl` (69),
`slow` (sleeps, for timeouts), `huge-output`, `dub-missing` (exit 3), and `fallback`, which
imitates the real script's command-line behaviour instead: `-S`, `-e`,
`--dub`, the non-TTY menu rule, the debug player output and the history line. Its query
decides what it finds: several shows, a single one, a single one with one episode, one
without episodes, none, or a blocked request. It has no functions for the bridge (70).

With these, the **real bridge file** and the **real stand-in scripts** are executed in
CI by `dash`, `bash --posix` and `busybox sh`.

Each run asserts the exact protocol output and exit code. This is the test that catches
a bridge that works only in bash.

A shell that is not installed is skipped with a printed note. With the variable
`MOONREEL_REQUIRE_SHELLS` set, as in CI, it fails the test instead.

**3. The real script with a fake network** (maintainer only, not in the public
repository). The pinned upstream script runs unmodified with a fake `curl` first on
`PATH` that serves recorded pages by URL. This exercises upstream's real parsing through
Moonreel's real bridge, offline. The recorded pages belong to a third-party site and are
kept in a private folder, not committed. It is run before every pack release
([12](12-updates.md#publishing-an-engine-pack-when-upstream-changes)).

**Engine behaviour tests** (with a fake runner in place of a shell): pack hash checks
refuse a tampered file; mode selection and the switch to fallback on exit 70 with one
retry; timeouts kill the process group; the 1-second spacing and concurrency limits
(paused Tokio clock); the error-mapping table row by row; the health banner rule
(three failures, two shows, ten minutes, cleared by a success); source-ref lookup order
and the three-searches-per-hour limit; link choice for every quality preference
including the subtitle preference and the fallback flag.

## Player

- **State machine and rules** against a mock `PlayerPort`: the session steps, resume
  thresholds, each of the four ways an episode becomes watched, never un-watching through playback,
  auto-next and its cancellation, range play, quality change inside and outside the
  10-minute window, re-resolve once on stream death, back-end fallback order.
- **mpv IPC client** against a **fake mpv** (`crates/player/src/bin/fake-mpv.rs`, built only
  with the feature `fake-mpv`, which `--all-features` turns on): a test helper binary that opens the socket, follows a script of expected commands and
  replies, and can misbehave (never create the socket, close mid-session, send malformed
  JSON, reply out of order). Covers property observation, the load sequence, list-valued
  options sent as arrays, key-binding messages, and degradation to launch-only.
- **Downloaded episodes** in a session: they play with an engine that reaches nothing, from one to
  the next; a missing, returned and broken file; the version is never switched. What is on the disk is
  looked up in a temporary folder.
- **Argument builders** for mpv, VLC, Syncplay and the custom command, as tables
  from `StreamLink` to argument vectors, including URLs with spaces, quotes, `%`, `:` and
  `,`; dropped empty placeholders; no shell involved.
- **Skip segments:** offer window, the 5-second minimum, the duration-shift rule, the
  outro-near-end rule.
- **In-window back end:** a smoke test that creates a libmpv handle with `vo=null`,
  loads a generated two-second test clip and observes position and end of file. Drawing,
  transparency, resize and fullscreen are manual (release checklist).
- **Real mpv** (optional job, where mpv is installed on the runner): start external mpv
  with `--vo=null --ao=null`, play the generated clip over the real socket, then a stream that
  breaks off halfway, then a downloaded file whose folder also holds the subtitles of another
  episode, then one between two others, once with mpv's own `autoload.lua` (looked for in
  `/usr/share/mpv/scripts`) and once with `autocreate-playlist`. Until there is such a job, by hand:
  `cargo nextest run -p moonreel-player --all-features --run-ignored only`.

## Downloads

- **Fake tools:** one helper binary (`crates/downloads/src/bin/fake-download-tool.rs`, built only
  with the feature `fake-tools`) that runs under the names `yt-dlp`, `ffmpeg`, `ffprobe` and `curl`, parses the
  arguments Moonreel sends, prints progress lines and leaves the files the real ones leave. The
  last part of the address is the scenario, since a tool gets no variables from a test. For
  yt-dlp: `ok`, `half` (stays there, with a child of its own), `silent`, `forbidden`, `full`,
  `recut`, `shorter`, `shorter-unnamed`, `no-data`, `delegated`, `encrypted`, `encrypted-long`,
  `two-formats`, `noisy`; for ffmpeg: `ok`, `half`, `forbidden`, `full`, `skips`.
- **Real tools**, by hand, against a server on this computer and a generated video:
  `cargo nextest run -p moonreel-downloads --all-features --run-ignored only`. It stops and
  resumes both tools and checks that the result is whole, also with an encrypted stream, a
  segment that is missing and a stream that has become shorter. It also puts each kind of
  subtitles into a file and looks for them with ffprobe.
- **State machine:** every transition in [06](06-downloads.md#states), restart recovery
  from each persisted state, parallel limit, reorder, queue-wide pause, duplicate
  refusal, automatic retries and the codes that must not retry, the three-in-a-row rule.
- **Progress parsing** for both tools, including unknown totals and fragment counts.
- **Naming:** table tests for every token, and property tests for the sanitiser (output
  never contains forbidden characters, never exceeds 120 bytes per segment, never splits
  a UTF-8 character, is never empty and never equals a name that Windows reserves).
- **Finish step:** subtitle embed, fall back to sidecar, verification failure keeps the
  file, repeatable after a simulated crash, and that a playback session finds what was put away.
- **Disk-space check** against a fake free-space provider.
- **Closing the window:** the cases are a table over the host's state machine, which knows
  nothing of the window. What the host asks of the desktop over D-Bus runs against fake
  services on a bus of the test's own, which needs `dbus-daemon`, never on the user's.

## Storage

- Each migration: start from the previous schema with sample rows, migrate, assert.
- The backup-before-migrate rule and the newer-schema read-only rule.
- Repository tests on a temporary database: the progress-count rule, automatic status
  changes, Continue watching derivation, history clear scopes, export and import
  round-trip and merge.
- Secrets: keychain path with a mock store; file fallback with permission check;
  migration back into the keychain.

## Catalog and trackers

HTTP is mocked with a local mock server in tests.

- **AniList client:** each query's shape; alias batching; rate limiter (20 per minute,
  burst 5, back-off on low remaining, full stop on 429) with a paused clock; cache
  lifetimes; adult entries dropped.
- **Title matcher:** a corpus file `tests/data/title-pairs.tsv` (source title, candidate
  titles, expected outcome: matched, tentative, unmatched) with at least 200 rows
  covering season markers, punctuation, romaji against English, and near-identical
  sequels. Thresholds change only together with this file.
- **Show identity:** results with and without AniList, and when a newer search takes over; a
  wrong guess corrected, twice at once and after it was cut off, while an episode plays; a match
  chosen by hand and progress from before the guess left alone; the order of the titles a show is
  looked up by, and three searches an hour. In the host, a made-up script in fallback mode names
  the true ID when an episode is played.
- **AniSkip client:** found, not found, HTTP error, timeout; cache lifetimes; the second question
  with the file's length; nothing asked while the setting is off.
- **Sync engine:** the decision table in
  [08](08-metadata-and-trackers.md#sync) row by row; safe-merge cases; conflicts; the
  "applying a remote change is a local change for the other trackers, without loops"
  property with three mock trackers; retry schedule; first-sync merge.
- **Each tracker client:** status and score mapping round-trips (including MAL's
  rounding rule); sign-in flows with state and PKCE checks; token refresh; 401 handling;
  MAL client revocation.
- **Deep-link handler:** accepts only known paths with a matching pending state.

## Updates

With test keys generated in the test:

- **The list:** a valid one is accepted; a bad signature, a lower `sequence`, an unknown schema and an
  oversized file are each refused and the stored list is kept; the spare key is accepted and
  retires the current one; an entry that cannot be read is left out alone.
- **Choosing a pack:** the [table](12-updates.md#choosing-a-pack) row by row, then every combination of the states
  of two packs, the pin, the setting and who asks, with rules that hold everywhere: nothing
  revoked is ever used, the timer never tests, and it always comes to rest.
- **The timer never reaches the source:** a paused clock, seven days, and an engine that counts.
- **Downloads:** cut, too long, dripping, another checksum, the next address after a bad one.
- **The builder** (`engine/manifest/build.test.mjs`, Vitest): each rule with a list that breaks it, and
  signatures by a made-up pair. A Rust test reads `manifest.source.json` as the app would, and
  `engine/fixtures/manifest/names.json` holds the names that both sides have to judge alike.
- Escape-hatch sanity checks; an untested pack replaced by a signed one.
- **The engine page:** each state of the engine and of its updates, each step of the dialog and where
  the focus is, and which banner is shown, against the mock that remembers what was done.

## Frontend

- **Spatial navigation** as pure functions: scoring, section policies, memory, traps,
  back handling, on rectangle fixtures for every screen layout at 1280×800.
- **Components:** each `components/ui` primitive in every state listed in `DESIGN.md`,
  with axe checks.
- **Screens:** rendered against a mocked `src/api` in each state from
  [02](02-screens-and-flows.md): loading, loaded, empty, error, offline, limited mode.
- **Player overlay:** controls map to the right `player_command` calls; capability flags
  hide what a back end cannot do.
- **i18n:** `npm run i18n:check`; a test that renders each screen with the pseudo-locale
  and fails on any visible string that is not bracketed.
- **Development gallery:** a `/dev/gallery` route (development builds only) showing every
  primitive and composed component in both themes and in controller size, used for
  design review against `DESIGN.md`.
- **Browser mode without a host:** `npm run dev:mock` serves the whole interface in an
  ordinary browser against the fixtures in `src/api/mocks/`
  ([19](19-stack.md#running-the-interface-without-the-host)). The "mocked `src/api`" above
  uses the same fixtures, so a screen and its test cannot drift apart.
- **Accessibility checks** call `axe-core` directly from a small test helper, with the
  `color-contrast` rule off: it cannot be computed in jsdom, and contrast is covered by
  the design checks.
- **Virtualised lists in tests:** jsdom has no layout, so a virtualised list measures an
  empty viewport and renders nothing. The shared list and grid components take their
  initial size from a test provider, so screen tests see rows.

## End-to-end

A built app started with test overrides (environment variables read only in builds with
the `e2e` feature): data folder in a temp directory, a fake engine pack, fake mpv, fake
download tools, catalog and trackers pointed at a local mock server.

| Variable | Holds |
|---|---|
| `MOONREEL_E2E_DATA_DIR` | Everything the app would otherwise keep in the user's folders: data, cache, logs, videos, and ani-cli's history (`ani-hsts`) |
| `MOONREEL_E2E_PACK` | The folder of a made-up engine pack |
| `MOONREEL_E2E_ANILIST` | `127.0.0.1:<port>` of a mock AniList, which is asked for AniSkip's paths as well, read only when `MOONREEL_E2E_DATA_DIR` is set too. Without both an `e2e` build asks neither |
| `MOONREEL_E2E_MANIFEST` and `MOONREEL_E2E_MANIFEST_KEY` | `127.0.0.1:<port>` of a server with a signed list at `/engine-manifest.signed`, and the public key of the throwaway pair that signed it. Read only when `MOONREEL_E2E_DATA_DIR` is set too. Without all three an `e2e` build trusts no list and asks for none. It never uses the keys of a normal build. The newest ani-cli of [the escape hatch](12-updates.md#the-escape-hatch) comes from the same server, at `/pystardust/ani-cli/master/ani-cli`: an `e2e` build never fetches the real script. The files of tools come from that server alone too: its list has to name addresses there, and any other host is refused |
| `MOONREEL_E2E_UPDATE` and `MOONREEL_E2E_UPDATE_KEY` | `127.0.0.1:<port>` of a server with the lists of versions at `/stable.json` and `/beta.json`, and the public key of a throwaway pair in the form of `tauri signer`. Read only when `MOONREEL_E2E_DATA_DIR` is set too. Without all three an `e2e` build looks for no new version of itself, whatever `tauri.conf.json` says |
| `MOONREEL_E2E_APPIMAGE` | The file that a new version takes the place of, and that is started then. Read only beside the two above. Without it an `e2e` build only announces |
| `MOONREEL_E2E_SEARCH_PATH` | Where programs are looked for in the place of `PATH`. The host's own tests give a folder with what the engine runs and no player, so that none of the machine's is found or started |
| `MOONREEL_FORCE_FALLBACK` | `1` runs every pack in fallback mode, for this run only: nothing of it is stored. Read in debug builds too, so that `npm run tauri dev` can try that mode while the bridge still fits |

An `e2e` build never installs or runs the pack of the app. It runs the pack of
`MOONREEL_E2E_PACK` only when both variables are set, the pack names the provider `e2e` and
its files pass their checksums; otherwise every engine operation is `engine.no_pack`. The
test that a build without the feature reads none of these variables is compiled without the
feature (a debug build reads `MOONREEL_FORCE_FALLBACK` alone, a release build nothing), so CI and the checks of [19](19-stack.md#checks-before-a-change-is-done) run the
host's tests once without `--all-features`.

`node scripts/e2e-pack.mjs <scenario> [folder]` writes such a pack and prints how to start
the app with it. `ok` runs in bridge mode: every query finds one show with three episodes,
and it makes a 90-second clip and a poster with ffmpeg and serves them on 127.0.0.1 until
stopped, together with a mock AniList that answers the queries the app sends with one made-up show
and, as AniSkip, an intro from 0:10 to 0:40 in every episode.
`renamed-function` fails the bridge's self-test and can search in fallback mode. Any other
folder of `engine/fixtures/fake-ani-cli/` gives a pack with that script.

`node scripts/e2e-update.mjs <old program> <new program> <folder>` lets a built app update itself, on
Linux and off the screen: its head has the two build commands. With a key pair, lists and a server of
its own it checks that a file with another key, an old genuine version under a new number and a file
at a foreign address are refused; that the new version takes the old one's place, starts once and goes on
with a download; that a download which begins meanwhile puts the restart off until [Restart now]; that a
Quit while the file is written ends the app for good, with the new version in its place; and that
"Restore backup" starts the app again, and changes nothing once the program was renamed. The programs are plain ones with the
mark of an AppImage, so the mount of a real one and its environment are only tried with packages.
`scripts/e2e-driver.mjs`, which it uses, knows nothing of updates: it starts an app in a window system
of its own without a network, and presses, types and reads through `WebKitWebDriver`.

### The flows

```bash
npm run e2e:build               # the app with the feature `e2e`, the fake player, the fake tools
npm run e2e                     # every flow, several side by side
npm run e2e -- --times 10 watch # one flow, over and over
```

They need `WebKitWebDriver`, KWin, `dbus-run-session`, `unshare` with user namespaces and ffmpeg, and no
package: the scripts ask the driver with `fetch`. Each flow has a window system, a session bus,
processes, a home folder with its XDG folders and ports of its own, and no network but 127.0.0.0/8.
So it reaches no service and no other flow, and finds no settings, keyring or trash of the user. It
runs the made-up engine pack with the mock AniList above, and in the place of
mpv and of yt-dlp, ffmpeg and ffprobe the programs that the tests of the player and of the downloads
use (`fake-mpv`, `fake-download-tool`). The engine's shell, sed, grep and curl are the machine's. A
signed list of engine packs is made with a key pair of the run. What a run wrote stays in
`target/e2e/<flow>-<number>/`: the app's log, what the player was told, and a picture of the screen
where a step failed.

| Flow | Asserts |
|---|---|
| `first-run` | Setup completes with fakes; Home renders with its featured show |
| `watch`: search, show, play | The player gets its keys and then the clip, from the beginning; a seek to the end makes the episode watched; the show is in the watchlist and in the history |
| `resume` | Home's "Continue" and, after its question, a row of the show page start at the saved position |
| `download` two episodes | Both files are there, named after the show; the Library tab lists them; with the servers closed, the player is given the file |
| `engine`: failure and pack update | The banner appears after failed searches; a pack from a signed list on this machine installs, takes the banner away and finds shows again |
| `keyboard` | Every item of the top bar is reached and opened by key, Ctrl+2 opens Browse, and an episode is found, played, paused, sought, followed by the next and stopped |

Tracker connect and sync, where a mock AniList is to receive the expected mutations, comes with the
trackers.

A step says what has to be seen after it: that a click was sent proves nothing. A step waits for what
it has to see, never for a length of time, and no run is repeated until it passes. The driver aims a
click by coordinates and divides them by the text scale, so it is exact at scale 1 alone, and the
flows refuse to run at another. A flow that fails now and then is a fault to find.

## Network allow-list

A test reads the hosts from the rows of
[13](13-legal-and-distribution.md#network-endpoints) that say "Moonreel", compares them with
the list in `crates/common`, and asserts that Moonreel's HTTP client refuses any other host, also as the target of a redirect. Hosts
that come from the signed manifest are not in that list: a client made for one download allows them
besides, and only that one. The client is the only
way Rust code makes requests (a clippy lint bans direct use of the HTTP library outside
`crates/common`), but for one: Tauri's updater plugin fetches a new version of the app with a client
of its own. It gets the same rules for redirects, time limits and the proxy, and the host looks at
the first address itself. A test refuses both a foreign address and a redirect to one. Requests made by ani-cli, players and download tools are outside this
check by nature; they go where the script and the stream point.

A frontend test holds the table of Settings → Privacy to the same two lists, read from the
client's source.

## Live check (run by hand)

`npm run canary [-- <pack folder>]` runs, against the real source, the engine self-test and
a second resolve for dub, in bridge mode and in fallback mode, and prints a table of mode,
step, outcome and duration. Without a folder it takes the pack of this build from
`engine/bundled/`. The folder can be one made like it, or that of a signed pack in the app's
`engine/packs/`, which is copied and never changed. That is eight engine operations. A resolve alone asks the source 8 to 11
times ([04](04-engine-ani-cli.md#timeouts-and-limits)), so a run makes about 40 requests.
It is run by hand before a pack release and when a problem is reported. It is never
scheduled on shared infrastructure ([G13](17-decisions.md)).

## CI

Public GitHub Actions, on every push to `dev` or `main` and on pull requests:

| Job | Runs on | Contains |
|---|---|---|
| `lint` | Linux | fmt, clippy, lint, typecheck, format check, i18n check, DESIGN.md lint, `design:check` and `design:contrast`, skills check, ShellCheck, `engine/manifest/build.mjs --check --without-current --short-lived` (an ffmpeg pin whose time is over gives a warning on the run, no failure: `--build` refuses it). Clippy runs once more on the app without `managed-downloads` |
| `generated` | Linux | `npm run gen:types` and `npm run gen:commands`, then fail if a committed file differs ([19](19-stack.md#typed-ipc)) |
| `supply-chain` | Linux | `cargo deny check`, `npm run licenses:check`, `npm audit --omit=dev` ([19](19-stack.md#dependencies-and-the-supply-chain)) |
| `rust` | Linux | `cargo nextest run --workspace --all-features --locked` including the shell-fixture runs; `cargo nextest run -p moonreel-desktop --locked` without features |
| `frontend` | Linux | Vitest |
| `e2e` | Linux | `npm run e2e:build`, `npm run e2e` ([End-to-end](#end-to-end)); what a failed run wrote is kept for a week |

A tag starts another workflow, which builds the packages, signs the AppImage for the updater and makes a
draft release ([12](12-updates.md#releasing-the-app)). It cannot be tried without a tag.

No job has network access to anything but package registries, GitHub and, for the build image, what
`packaging/Containerfile` names; none holds the manifest key.

## Performance checks

Measured by hand on the release checklist with the numbers written down, not gated in
CI.

| Measure | Budget | Where |
|---|---|---|
| Launch to interactive Home (cached) | under 2 s on a mid-range laptop, under 4 s on a Steam Deck | All |
| Scrolling a 500-poster grid | No dropped frames visible; memory stays flat | All |
| Idle memory, Home open | under 300 MB including the WebView | All |
| Idle CPU with nothing playing | under 1 % | All |
| Position updates while playing | At most one IPC event per second reaches the page | All |

## Release checklist

Run on a Linux desktop and on a Steam Deck, on the draft release's actual files.
Record the result in the release issue.

**Install and start**

- [ ] Fresh install on a machine (or VM) that never had Moonreel: it starts
- [ ] First-run setup: every missing tool installs; self-test passes
- [ ] Upgrade from the previous release keeps data; migration backup exists
- [ ] Uninstall leaves the data folder; "Delete all data" removes it

**Core**

- [ ] Search, open a show, play episode 1 in the default player
- [ ] Sub and dub; a show with no dub gives the right message
- [ ] Resume prompt; watched mark at the threshold; auto-next; previous and next
- [ ] Quality change during playback
- [ ] Skip intro button; auto-skip when turned on
- [ ] External mpv: now-playing bar controls work; closing mpv ends the session cleanly
- [ ] VLC and Syncplay launch (where installed); the watched question appears
- [ ] In-window player (where shipped): resize, fullscreen, mini player, second monitor,
      display scaling other than 100 %, sleep and wake, and no crash on quit while playing
- [ ] Media keys and OS now-playing

**Library and trackers**

- [ ] Watchlist statuses, score dialog, history, clear history scopes
- [ ] Export, wipe, import restores
- [ ] Connect each tracker on a test account; first-sync dialog numbers are right; a
      change on the tracker's website arrives; a conflict can be created and resolved

**Downloads**

- [ ] One episode; a range of five; pause, resume, cancel, retry, reorder
- [ ] Embedded subtitles show in an outside player; sidecar option writes the file
- [ ] Close the window with downloads running: each `downloads.on_close` choice
- [ ] A batch ends with one notification, and a click on it opens Downloads; a suspend is
      refused while downloading and allowed afterwards
- [ ] Offline (network off): downloaded episode plays; the rest of the app degrades as
      documented

**Engine and updates**

- [ ] Self-test passes in bridge mode; forced fallback mode (`MOONREEL_FORCE_FALLBACK=1` in a debug build) also plays
- [ ] A test manifest with a newer pack installs automatically
- [ ] Escape hatch: dialog texts, fetch, sanity checks, activation, removal

**Input and accessibility**

- [ ] Whole app keyboard-only, including the player
- [ ] Whole app controller-only, including search with the on-screen keyboard
- [ ] Screen reader pass over Home, a show page, the player controls and one dialog
- [ ] Text scale 150 %; reduced motion; light theme
- [ ] A second language selected: no English left on the main screens, no clipped text

**Steam Deck only**

- [ ] Added as a non-Steam game; starts in controller mode at 1280×800 in Gaming Mode
- [ ] Playback and downloads work in Gaming Mode; tokens file fallback notice appears
- [ ] Desktop Mode: tracker sign-in through the browser returns to the app

**After publishing**

The app finds no draft, so this is tried with the published release
([12, Releasing the app](12-updates.md#releasing-the-app), step 4).

- [ ] App update from the previous version through the in-app updater (not on the `system`
      kind, which must show the announce-only banner)
