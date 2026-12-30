# 15. Test strategy

What is tested, how, and what is not. Conventions: Rust tests in each crate's `tests/` folder
or a `_test.rs` companion file, never inline modules; frontend tests beside their source as
`*.test.ts(x)`; no Python.

This document says what exists. Where a kind of test is missing, it says so, under
[What is thin](#what-is-thin).

## Principles

1. **Everything that talks to the outside is behind a seam that a test can replace:**
   the player's control socket, the programs Moonreel starts, every HTTP service, the
   clock, the root of the file system.
2. **Automated tests never touch AniList, Kitsu, AniSkip, a tracker or GitHub.** They run
   offline, against a server on the same machine.
3. **Rules that are written as tables in these documents are tested as tables:** resume
   and watched rules, skip segments, sync decisions, the mapping of errors. Three tables
   are read from the documents themselves by a test: the settings of
   [09](09-settings.md), the player's errors and the catalogue of
   [10](10-errors-and-recovery.md), and the hosts of
   [13](13-legal-and-distribution.md#network-endpoints).
4. **A test waits for a signal, never for time:** no fixed sleeps, no automatic retries,
   no raised time-outs. Time is the paused Tokio clock or fake timers. A test that passes
   on the second run is a fault to find.

## Layers

| Layer | Tool | Runs in CI |
|---|---|---|
| Rust unit and integration tests | `cargo nextest` | Yes |
| Frontend unit and component tests, and the tests of the scripts | Vitest, Testing Library, axe | Yes |
| Static checks | `cargo fmt --check`, `cargo clippy -D warnings`, oxlint, `tsc`, `npm run format:check`, `npm run spdx:check`, `npm run i18n:check`, DESIGN.md lint, `npm run design:check` and `design:contrast`, generated IPC types and command names unchanged, `cargo deny check`, `npm run licenses:check`, `npm run skills:check`, `npm run size:check` on a build ([19](19-stack.md#checks-before-a-change-is-done)) | Yes |
| End-to-end on a built app | `scripts/e2e.mjs`, with `WebKitWebDriver` | [Yes](#the-flows) |
| Manual release checklist | People | Per release |

## Library

- **Parser** (`crates/library/tests/parser_test.rs`): names of files and folders as cases:
  a season folder with a second version of a file, underscores and "Part 2", specials with
  a decimal number, scene names with dots, films with a year and Unicode, a folder of
  extras.
- **Scanner** (`scanner_test.rs`), on folders made in a temporary place and a made-up
  lookup in the place of AniList: two cours in one folder, extras, subtitles beside a
  video, a film, a second scan that reads only what changed, a root that is gone, links
  that form a circle, a second season that follows a sequel.
- **Watcher** (`watcher_test.rs`): one test, that a video file raises a scan and another
  file does not.

The matcher has no test of its own: it is reached through the scanner's.

## Player

- **The session and its rules** against a made-up player, on a paused clock
  (`session_test.rs`, `rules_test.rs`, `range_test.rs`, `launched_test.rs`): the steps of
  a session, where it resumes, how an episode becomes watched and never unwatched by
  playing, the next episode and its countdown, a range, a player that was only started,
  the order in which back ends are tried.
- **mpv over its socket** against a **fake mpv** (`crates/player/src/bin/fake-mpv.rs`, built
  only with the feature `fake-mpv`, which `--all-features` turns on): a program that opens
  the socket, writes down what it is told, and can misbehave (end at once, never make the
  socket, drop the connection). Two snapshots hold the commands that load an episode.
- **Local files in a session** (`offline_test.rs`): from one to the next; a file that is
  missing, back again or broken.
- **Argument builders** for mpv, VLC, Syncplay and the custom command (`args_test.rs`), as
  tables from a file to an argument vector; no shell is involved.
- **Launch-only players** with a shell script in the place of one (`launch_only_test.rs`).
- **Skip segments** as tables (`segments_test.rs`).
- **Progress** written to a real database in a temporary folder (`progress_test.rs`).
- **Errors:** every error of the crate is a row of
  [10](10-errors-and-recovery.md#catalogue) (`error_test.rs`).
- **The player in the window** (`embedded_test.rs`): four tests with a made-up surface.
  Two of them start a real libmpv, so the tests need `libmpv` on the machine. That a frame
  does not hold up the thread that draws it is `src/embedded/timing_test.rs`. Drawing,
  transparency, resizing and full screen are tried by hand (release checklist).
- **The media controls of the desktop** (`media_controls_test.rs`).
- **Real mpv**, by hand: `cargo nextest run -p moonreel-player --all-features --run-ignored only`
  runs four tests that need `mpv` and `ffmpeg`. Their names still speak of qualities and
  downloaded files, from the time before the library was local.

## Tools

`crates/tools/tests/`, with shell scripts as the programs, in a temporary folder:
discovery (the user's path, copies that are too old, the Flatpak mpv, the mpv of the
AppImage, VLC, Syncplay, ffmpeg), starting a program, its time limit, cancelling and ending
the whole group on a paused clock, what an AppImage adds to the environment being taken out
of what a player gets, the package command of each family of systems, and versions.

## Storage

- Each migration: start from the previous schema with sample rows, migrate, assert.
- The backup before a migration, and the read-only rule for a newer schema.
- Repository tests on a temporary database: the library, the progress-count rule,
  automatic status changes, Continue watching, the scopes of clearing the history, export
  and import with their merge.
- Settings: the registry against the tables of [09](09-settings.md).
- Damaged data and its recovery; "Delete all"; putting a file in the place of another.

## Catalog

HTTP is answered by a mock server on the same machine (`wiremock`).

- **AniList client:** each query's shape, the batching by aliases, and what becomes of
  each kind of answer.
- **The rate limiter** (`limiter_test.rs` of `crates/common`), on a paused clock, as
  [08](08-metadata-and-trackers.md#rate-limit) has it.
- **Caches:** shows, the rows of Home (`rows_test.rs`), filtered lists, schedules, studios and
  people (`answers_test.rs`), pictures and the narrower ones made of them, and their lifetimes.
- **What a list costs** (`queries_test.rs`): 200 shows take as many queries as two.
- **Lists and search results**, and **which show a file is**
  ([08](08-metadata-and-trackers.md#which-show-a-file-is)).
- **AniSkip client:** found, not found, an error, a time-out; nothing asked while the
  setting is off.

The Kitsu client has no test.

## Trackers

- **Sync** against trackers held in memory (`orchestrator_test.rs`): a list that is read
  before it is written, rewatch counts that never go down, a score that is not synced, a
  show that was removed and stays away, a push that sends nothing when nothing is new,
  progress that fell on the tracker and falls here with the positions kept, a pull of only
  the changes, a show that fails while the others go on, a conflict. The table of
  [08](08-metadata-and-trackers.md#sync) is tested row by row (`sync_test.rs`), with the
  mapping of statuses and scores.
- **The service** (`service_test.rs`), on a paused clock: the first sync, quick changes that
  go out as one, the retry schedule to its end, a tracker out of reach, a sign-in that ended, a client of the user's own before the
  built-in one, and nothing that is synced or queued before the first sync.
- **A sign-in that waits** (`sign_in_test.rs`): the answer is taken only for a sign-in
  that was started here, with its `state`, within ten minutes; a link must name the `state`.
- **The page the browser comes back to** (`loopback_test.rs`): it is bound to this computer,
  answers only the right `state`, and closes after it.
- **The two clients** against a mock server (`clients_test.rs`): what is sent and read for a
  list and for one entry, both grants to their end, the renewal of MyAnimeList's token before
  it ends and after a 401, and when AniList's token ends.
- **What an account adds beside its list** (`account_test.rs`, `mal_account_test.rs`): what is asked and how
  long an answer stays, and that nobody is asked without an account.
- **The entry an AppImage writes for its links** (`scheme_test.rs` of the host), and the scheme in
  every desktop file of the repository (`scripts/packaging.test.mjs`).
- **The token file** round trip (`sync_test.rs`).

## Updates

With test keys made in the test, against a server on the same machine:

- **The check** (`crates/updates/tests/app_test.rs`): the list and its limits, the two
  channels, when a check is due on a paused clock, what is offered and what is skipped.
- **Replacing an AppImage** (`src/image_test.rs`): only the file that runs, only by an
  AppImage, and what an interruption leaves.
- **In the host** (`src-tauri/src/updater_test.rs`): a file signed by another key, another
  file than the signed one, a genuine file of another version and a file at a foreign
  address are each refused. These are compiled only with the features `e2e` and
  `managed-downloads`.

## The host

`src-tauri` has a `_test.rs` beside most modules: the commands of the catalogue, the
history, the library, the settings and the app; logging, diagnostics, the gamepad, the
picture protocol, the restart, the test overrides. `tests/ipc_contract_test.rs` holds the
names of the commands in the handler list, in `build.rs`, in the capability and in the
generated file to one another ([19](19-stack.md#typed-ipc)).

## Frontend

- **Screens:** rendered through the routes against a mocked `src/api`, with the fixtures of
  `src/api/mocks/` and their scenarios (`worst`, `empty`, `offline`, `slow`, `no-player`,
  `large` with 2,000 shows, and others). The Schedule screen has no test.
- **Components:** the primitives of `src/components/ui/` that have a test are tried in
  their states, with axe checks. Not every primitive has one.
- **Spatial navigation** (`src/nav/spatial.test.ts`): the choice among rectangles as a pure
  function, on a grid of posters and on layouts of 1280×800, and the moves on a page whose places
  a test sets (`src/test/layout.ts`): groups, memory, layers, scrolling, the bump. Beside it the
  arrow keys (`keys.test.ts`), the buttons of a controller and the hint bar on whole screens
  (`useGamepad.test.tsx`), and the input mode (`inputMode.test.ts`).
- **Player overlay:** controls map to the right `player_command` calls; capability flags
  hide what a back end cannot do.
- **i18n:** `npm run i18n:check`; a test that renders the app with the pseudo-locale and
  fails on any visible string that is not bracketed (`src/app/App.test.tsx`).
- **Development gallery:** a `/dev/gallery` route (development builds only) showing the
  primitives and composed components in both themes and in controller size, used for
  design review against `DESIGN.md`. The parts of the screens themselves (the filter bar, the
  calendar cell, the person line, the list editor, the selection bar, the year of days, the search,
  the on-screen keyboard and the hint bar) are looked at where they stand, in `dev:mock`. A test holds that neither it nor the mock is in a
  build (`scripts/mock-drop.test.mjs`).
- **Browser mode without a host:** `npm run dev:mock` serves the whole interface in an
  ordinary browser against the fixtures in `src/api/mocks/`
  ([19](19-stack.md#running-the-interface-without-the-host)). The "mocked `src/api`" above
  uses the same fixtures, so a screen and its test cannot drift apart.
- **Accessibility checks** call `axe-core` directly from a small test helper
  (`src/test/axe.ts`), with the rules `color-contrast` and `region` off: contrast cannot be
  computed in jsdom and is covered by the design checks.
- **Virtualised lists in tests:** jsdom has no layout, so a virtualised list measures an
  empty viewport and renders nothing. The shared list and grid components take their
  initial size from a test provider, so screen tests see rows.

The scripts under `scripts/` have tests of their own, which Vitest runs with the rest: the
release, the notices, the licences, the changelog, the packaging files, the design export
and its contrast, the skills, the generated command names, the SPDX lines, and the links of
the two READMEs.

## What is thin

By the number of tests and by what they reach. A change in one of these areas is checked by
hand, or brings its tests with it.

| Area | What there is | What is missing |
|---|---|---|
| **Trackers** | Sync against trackers in memory; the service on a paused clock; the clients over HTTP, with a 429 in mid-sync; both sign-ins to their end, the renewal of a token, a client that was taken back | A link opened by a real browser, the keychain and its file fallback. No real account has been tried by a test or written down ([appendix B](appendix-b-open-spikes.md#s9-anilist-sign-in)) |
| Library | Twelve tests | The matcher by itself; a corpus of real names with the outcome each should have; the watcher beyond one case |
| Kitsu | None | The client, its two requests and its cache |
| The host's commands | Catalogue, history, library, settings, app | The commands of the local library, the player, the setup, the trackers and the updates, but for what [the flows](#the-flows) use of them; the video surface |
| Spatial navigation | The rules, on made-up layouts; the gamepad hook | Layouts measured on the real screens |
| End-to-end | [Seven flows](#the-flows) in the window of the app: the setup, Home, Browse, a show, both ways to play in mpv, both trackers, the keyboard | A gamepad, a second window size, VLC and Syncplay, the offline states |

## End-to-end

A built app started with test overrides: environment variables that only a build with the
feature `e2e` reads (`src-tauri/src/overrides.rs`). A server they name has to be on
127.0.0.1.

| Variable | Holds |
|---|---|
| `MOONREEL_E2E_DATA_DIR` | Everything the app would otherwise keep in the user's folders: data, cache, logs. The others are read only beside it |
| `MOONREEL_E2E_ANILIST` | `127.0.0.1:<port>` of a mock AniList, which is asked for AniSkip's paths and those of MyAnimeList (`/mal/…`) as well. Without it an `e2e` build asks none of them. With it the clients of both trackers have a made-up ID, and tokens are kept in a file in the data folder, never in the keychain |
| `MOONREEL_E2E_FOLDER` | What the dialog for a library folder answers with, without being shown: it belongs to the desktop, where no driver reaches it |
| `MOONREEL_E2E_UPDATE` and `MOONREEL_E2E_UPDATE_KEY` | `127.0.0.1:<port>` of a server with the lists of versions at `/stable.json` and `/beta.json`, and the public key of a throwaway pair in the form of `tauri signer`. Without them an `e2e` build looks for no new version of itself, whatever `tauri.conf.json` says |
| `MOONREEL_E2E_APPIMAGE` | The file that a new version takes the place of, and that is started then. Without it an `e2e` build only announces |

Kitsu has no override: an `e2e` build has nothing to point it at.

The test that a build without the feature reads none of these variables is compiled without
the feature, so CI and the checks of [19](19-stack.md#checks-before-a-change-is-done) run
the host's tests once without `--all-features`. The checks of the packages refuse a program
that holds the name of one.

`node scripts/e2e-update.mjs <old program> <new program> <folder>` lets a built app update
itself, on Linux and off the screen: its head has the two build commands. With a key pair,
lists and a server of its own it checks that the new version is downloaded, takes the old
one's place and starts; that what is not signed for it is refused; that a Quit while the
file is written ends the app for good; and that "Restore backup" starts the app again. The
programs are plain ones with the mark of an AppImage, so the mount of a real one and its
environment are only tried with packages. CI does not run it. `scripts/e2e-driver.mjs`,
which it uses as `scripts/perf.mjs` does, knows nothing of updates: it starts an app in a
window system of its own without a network, and presses, types and reads through
`WebKitWebDriver` ([S23](appendix-b-open-spikes.md#s23-end-to-end-driver)). An app that does
not answer the driver within 10 s is started again, at most three times in all: the driver
can be there before the app listens for it, and is then never answered.

### The flows

```bash
npm run e2e:build               # the app with the feature `e2e`, and the fake player
npm run e2e                     # about a minute; -- [--times N] [--jobs N] flow … for some of them
```

| Flow | What it proves |
|---|---|
| `first-run` | The setup with a folder, the scan, the rows of Home, the preview of a card, My Library |
| `browse` | Filters and the order, and Back to the same results |
| `show` | The tabs of a show and the way to a related one |
| `own-window` | mpv in a window of its own, for which `fake-mpv` stands in: the bar, the watched mark, the next episode, resuming, the history |
| `in-window` | The real libmpv with real files: Up next, the end of a show, the show completed |
| `sync` | Both sign-ins, the comparison before the first sync, an edit in either direction, a conflict settled both ways, removing here and everywhere |
| `keyboard` | The arrow keys, Back and the search without a pointer |

The world of a flow is made by `scripts/e2e-world.mjs`: six short clips made with ffmpeg in three
folders, and a made-up `xdg-open` that writes down what would be opened in the browser. Every flow
ends by checking that no file in those folders was touched. `scripts/e2e-services.mjs` is AniList
and MyAnimeList, with lists that a flow can read and change. `sync` takes a minute, since it
keeps the pace that the app keeps with AniList.

CI runs all seven on every push. The runner has no graphics card and no sound device
([S23](appendix-b-open-spikes.md#s23-end-to-end-driver)).

What the driver gives a flow: a window system, a session
bus, processes, a home folder with its XDG folders and ports of its own, and no network but
127.0.0.0/8. So a flow reaches no service and no other flow, and finds no settings, keyring
or trash of the user. It needs `WebKitWebDriver`, KWin, `dbus-run-session`, `unshare` with
user namespaces and ffmpeg, and no package: the scripts ask the driver with `fetch`. What a
run wrote stays in `target/e2e/<flow>-<number>/`.

The rules a flow keeps: a step says what has to be seen after it, since a click that was
sent proves nothing. A step waits for what it has to see, never for a length of time, and
no run is repeated until it passes. The driver aims a click by coordinates and divides them
by the text scale, so it is exact at scale 1 alone, and refuses to run at another.

## Network allow-list

A test reads the hosts from the rows of
[13](13-legal-and-distribution.md#network-endpoints) that say "Moonreel", compares them with
the list in `crates/common`, and asserts that Moonreel's HTTP client refuses any other host,
also as the target of a redirect. The client is the only way Rust code makes requests (a
clippy rule bans direct use of the HTTP library outside `crates/common`), but for one:
Tauri's updater plugin fetches a new version of the app with a client of its own. It gets
the same rules for redirects, time limits and the proxy, and the host looks at the first
address itself. A test refuses both a foreign address and a redirect to one.

The same test holds the addresses that may be opened in the browser: three hosts, and on
GitHub only pages of Moonreel's repository.

A frontend test holds the table of Settings → Privacy to the same two lists, read from the
client's source.

## CI

Public GitHub Actions (`.github/workflows/ci.yml`), on every push to `dev` or `main` and on
pull requests. Every job runs on `ubuntu-24.04` and may only read the repository.

| Job | Contains |
|---|---|
| `lint` | The skills restored and checked; fmt; clippy on everything with all features, and once more on the host and `crates/tools` without default features; lint, typecheck, format check, SPDX check, i18n check, DESIGN.md lint, `design:check` and `design:contrast` |
| `generated` | `npm run gen:types` and `npm run gen:commands`, then fail if a committed file differs ([19](19-stack.md#typed-ipc)) |
| `supply-chain` | `cargo deny check`, `npm run licenses:check`, `npm run notices`, `npm audit --omit=dev` ([19](19-stack.md#dependencies-and-the-supply-chain)) |
| `rust` | `cargo nextest run --workspace --all-features --locked`, then `cargo nextest run -p moonreel-desktop --locked` without features, both with the profile `ci` of `.config/nextest.toml` |
| `frontend` | Vitest |
| `e2e` | `npm run e2e:build`, then `npm run e2e`; what a failed run wrote is kept for a week |

Another workflow builds the packages and publishes a release
([12](12-updates.md#releasing-the-app)). It runs on a push to `main`, on a tag `v…` and by
hand, so it cannot be tried without publishing.

No job of `ci.yml` holds a key or a secret.

## Performance checks

The size of what is built is checked in CI (`npm run size:check`,
[19](19-stack.md#limits-on-size)). Time and memory are measured by a script, on Linux, and
written down for each release ([G85](17-decisions.md)).

```bash
npm run perf:build              # a release build with the feature `e2e`
npm run perf                    # about two minutes; -- --starts N for more or fewer than five
```

`scripts/perf.mjs` fills the database of a built app with the 2,000 shows of the scenario
`large` (`src/api/mocks/large.ts`), gives it pictures and a mock AniList, and starts it off
the screen, 1280×800, with [the driver](#the-flows). It takes the median time of several
starts, scrolls Home, its longest row, the grid of My Library and a long list at 3,000 px a second for
five seconds each, and prints a table. A second table has the memory of each process, also after
ten rounds through the main screens and after a video, which shows what only grows. The machine should have little else to do meanwhile.

Only a budget that counts something is **gated**: the script ends with an error when one is
not met. A time or an amount of memory depends on the machine, and is for a person to judge.

| Measure | Budget | Checked by |
|---|---|---|
| Home, first content from the cache | 1.0 s on a laptop, 2.5 s on a Steam Deck | `npm run perf` |
| Home, usable | 2 s, 4 s | `npm run perf` |
| Scrolling Home, its longest row, a grid of 2,000 and a list | 95 % of the frames under 20 ms (33 ms on a Deck), none over 100 ms | `npm run perf` |
| A preview card | Opens on the frame after its delay; only `transform` and `opacity` change | By hand |
| Commands before Home's first content | At most 3 | `HomeScreen.test.tsx` |
| Commands for a card, or asked for by scrolling | None | `HomeScreen.test.tsx`; `npm run perf`, **gated** |
| Requests to AniList to open Home | At most 4 cold, and none within the lifetime of the cache, both **gated** | `npm run perf` |
| Entry script, any other chunk, the styles | 450 kB, 250 kB, 100 kB | `npm run size:check`, **gated** in CI |
| Memory, Home open; a grid of 2,000 | 300 MB; 400 MB, with the processes of the WebView | `npm run perf` |
| Processor with nothing playing | Under 1 % | `npm run perf` |
| Position updates while playing | At most one a second reaches the page | `crates/player/tests/session_test.rs` |

### Measured

On 2026-12-30, on a desktop with 8 cores under CachyOS, WebKitGTK 2.54.6, a release build,
five starts. A Steam Deck has not been measured. The script judges by the budgets for a
laptop.

| Measure | Result | |
|---|---|---|
| Home, first content from the cache | 250 ms | Met |
| Home, usable | 405 ms | Met |
| Scrolling Home | 96 % of the frames under 20 ms, the longest 52 ms | Met |
| Scrolling its longest row | 75 %, the longest 60 ms; from 62 to 80 % in other runs | **Over** |
| Scrolling a grid of 2,000 | 98 %, the longest 54 ms | Met |
| Scrolling a list of 1,840 | 99 %, the longest 22 ms | Met |
| Commands asked for by scrolling | 0 | Met |
| Requests to AniList, cold | 3 | Met |
| Requests to AniList within the lifetime of the cache | 0 | Met |
| Memory, Home open | 399 MB | **Over** |
| Memory, a grid of 2,000 | 516 MB | **Over** |
| Processor with nothing playing | 0 %; 1.7 % in an earlier run | See below |

What is known of those over budget:

- **The row.** It was taken apart when Home had one row of 2,000 posters: the cost was in
  pictures seen for the first time, together with the soft edge that `DESIGN.md` gives a row.
  Without pictures every frame was in time; without the edge 93 to 99 % were, and 98 to 100 %
  once the pictures were known. Runs differed, from 86 to 99 %. The rows of today have the
  same edge; what they cost apart from it has not been measured.
- **Memory.** An app with an empty database already takes 319 MB: the page 158, the app 129
  and the WebView's network process 32. What came on top was mostly dead objects of the
  page's scripts, and freed blocks that the app's allocator kept
  ([G101](17-decisions.md)). Both are held back now, and what is left of the page has not
  been taken apart. In MB, before and after:

  | Moment | App | Page | Together |
  |---|---|---|---|
  | Home open | 153, now 137 | 232, now 230 | 416, now 399 |
  | A grid of 2,000 | 188, now 143 | 413, now 342 | 632, now 516 |
  | Home, after the grid and a list | 190, now 134 | 569, now 306 | 790, now 467 |
  | Home, after ten rounds through the main screens | 209, now 135 | 635, now 320 | 875, now 483 |
  | Home, after a video | 243, now 162 | 620, now 322 | 895, now 512 |
- **The processor.** After some starts WebKit goes on drawing 60 times a second for the
  rows that can be scrolled, although nothing on the page changes. It stops about five
  seconds after Home has been left once.

## Release checklist

Run on a Linux desktop and on a Steam Deck, on packages built from the commit that is to be
released ([12](12-updates.md#releasing-the-app), step 2). Record the result in the release
issue.

**Install and start**

- [ ] Fresh install on a machine (or VM) that never had Moonreel: it starts
- [ ] `install.sh` installs, updates and removes, in each of its formats
- [ ] First-run setup: the notice, the tools that were found, a folder added and scanned
- [ ] Upgrade from the previous release keeps data; migration backup exists
- [ ] Uninstall leaves the data folder; "Delete all" removes it and touches no library folder

**Library**

- [ ] A folder with seasons, a film, specials and extras is recognised; nothing in it is
      changed (compare a listing with times from before and after)
- [ ] A file added while Moonreel runs appears; one taken away is marked as missing
- [ ] A folder that was matched wrongly is matched by hand

**Playback**

- [ ] Play an episode in the window: resize, full screen, mini player, second monitor,
      display scaling other than 100 %, sleep and wake, and no crash on quit while playing
- [ ] Resume prompt; watched mark at the threshold; the next episode; previous and next
- [ ] Audio and subtitle tracks, a subtitle file beside the video, the context menu
- [ ] Skip intro button; auto-skip when turned on
- [ ] External mpv: the controls work; closing mpv ends the session cleanly
- [ ] VLC and Syncplay launch (where installed); the watched question appears
- [ ] Media keys and the desktop's media controls

**Catalogue, list and trackers**

- [ ] Home, Browse, the search and a show page with and without a connection
- [ ] My List: statuses, the list editor, collections, several shows at once, score, history, the scopes of clearing the history
- [ ] Export, wipe, import restores
- [ ] Connect each tracker on a test account, with a client ID of one's own, once through the
      browser and once by pasting; the comparison before the first sync is right; a
      change on the tracker's website arrives; a change here arrives there; a conflict can
      be made and resolved; a list that nobody changed sends no write

**Input and accessibility**

- [ ] Whole app keyboard-only, including the player
- [ ] Whole app controller-only, including search with the on-screen keyboard
- [ ] Screen reader pass over Home, a show page, the player controls and one dialog
- [ ] Text scale 150 %; reduced motion; light theme

**Speed**

- [ ] `npm run perf` on both machines, with the numbers written down
      ([Performance checks](#performance-checks))

**Steam Deck only**

- [ ] Added as a non-Steam game; starts in controller mode at 1280×800 in Gaming Mode
- [ ] Playback works in Gaming Mode
- [ ] Desktop Mode: a tracker sign-in through the browser

**After publishing**

Only a published release can be found by the app
([12, Releasing the app](12-updates.md#releasing-the-app), step 4), and only a build with an
updater key looks for one.

- [ ] App update from the previous version through the in-app updater (not on the `system`
      kind, which must show the announce-only banner)
