# 16. Roadmap

Build order from [G14](17-decisions.md). Every phase ends in something a person can use,
and the riskiest piece (the in-window player) is never on the critical path: the app is
complete without it.

No dates. Sizes are relative: S is days, M is a couple of weeks, L is a month or more of
one person's focused time. They are guesses.

```
P0 spikes ─► P1 engine + mpv ─► P2 catalog + library ─► P3 downloads ─► P4 packs, updater, Linux packages ═► ALPHA
                                                                              │
              P7 trackers ◄── P6 in-window player (a, b, c) ◄── P5 Windows + macOS ═► BETA
                  │
                  └─► P8 controller UI + Steam Deck ─► P9 hardening ═► 1.0
```

P6, P7 and P8 do not depend on each other and may be reordered or run side by side.

## P0. Spikes (S)

Throwaway experiments that answer the questions in
[appendix B](appendix-b-open-spikes.md). No product code.

| Must be answered before P1 | May wait |
|---|---|
| S1 bridge loading under each shell | S7, S8, S10 in-window player per OS (before P6) |
| S2 fallback mode's menu stand-in | S9, S11, S12 tracker sign-in details (before P7) |
| S4 mpv control socket details | S3 Windows shell runtime (before P5) |
| S22 the fallback-mode facts read from source | S6 yt-dlp resume (done) |
| S17 DESIGN.md tooling | The rest: before the phase named in appendix B |

S1, S2 and S22 touch the real source site and are run by hand, or by an agent only on an
explicit request ([appendix B](appendix-b-open-spikes.md)). They are the one outside dependency
at the start of the project.

**Exit:** each "before P1" spike has a written result in appendix B. Any document that a
result contradicts is corrected before code is written.

The macOS and Windows runs of S1, S2 and S4 need machines this stage may not have. Linux
must be answered before P1; the other two systems are answered at the start of P5.

## P1. Engine and external mpv, Linux (M)

The thinnest slice that plays an episode.

- Workspace, crates, IPC plumbing, error type, logging, settings storage
  ([03](03-architecture.md)).
- The toolchain pins, lint and format setup, generated IPC types, the browser mode with a
  mock host, the licence and advisory checks, and the skills tooling, all as fixed in
  [19](19-stack.md).
- `engine`: one bundled pack, bridge mode, fallback mode, error mapping, health log,
  fixtures and shell tests ([04](04-engine-ani-cli.md)).
- `tools`: discovery only (no managed installs yet).
- `player`: the session state machine, `mpv` back end over the control socket, resume
  and watched rules ([05](05-player.md)). Skip segments wait for P2, which brings the
  show identity they need.
- `storage`: the first migration with only the tables this slice uses: `settings`,
  `shows`, `source_refs`, `source_episodes`, `watch_progress`,
  `history_events`, `engine_packs`, `engine_health`, each with its full columns
  ([07](07-data-and-storage.md)). The second one adds `unmatched_shows` for fallback mode.
- UI: shell, Search (text results with placeholder posters), a minimal show page
  (episode list, play), now-playing bar, the first design-system primitives
  ([`DESIGN.md`](../DESIGN.md)).
- `catalog_show` in its smallest form, for the saved positions that the episode list and
  the resume question need. It asks neither the source nor AniList.
- The bar's "More" controls for external mpv: volume, mute, subtitles on or off, quality
  and speed. Subtitle size and delay come later.
- Translations scaffolding from the first string ([14](14-i18n-and-accessibility.md)).
- Features: F-SRCH-1, F-SRCH-3, F-PLAY-2, F-PLAY-4 to F-PLAY-7, F-PLAY-11, F-UI-2 (partly),
  F-UI-4.

**Exit:** on a Linux machine with mpv installed: search, pick a show, play, close, play
again and resume; next and previous work; the watched mark is stored. Engine tests run
under dash, bash and BusyBox in CI. `npm run dev:mock` shows the same screens in a browser
with no host, and every check in [19](19-stack.md#checks-before-a-change-is-done) passes
in CI.

**Where P1 stands (2026-12-26): local checks and CI pass, the live walk is open.** Every part above is built,
and the exit's steps have been walked on Linux with a made-up engine pack and a real mpv.
Open:

- More green runs on Windows. Every CI job passed on 2026-12-26 (`bcf8fee`), after three runs in
  which the shell tests failed there now and then because `/tmp` had gone (fixed in `d4e8a0f`).
- The walk against the real source, by hand, with the engine pack of the app: search, pick a
  show, play, close, play again and resume, next and previous, one dub, one quality change,
  close the window while playing. Result: not yet run. Record the date and the versions of
  Moonreel, ani-cli, mpv and the distribution here.
- A look by eye at the search and show screens and at the component gallery, in both themes.

## P2. Catalog, library and history (M)

- `catalog`: AniList client with the rate limiter, image cache and protocol, AniSkip
  client, title matching and re-matching ([08](08-metadata-and-trackers.md)).
- `storage`: the tables of the library, Continue watching, skip times and recent searches,
  as further migrations ([07](07-data-and-storage.md)). The tables for downloads and trackers
  arrive with their code, in P3 and P7.
- `player`: skip segments in external mpv, manual and automatic
  ([05](05-player.md#skip-segments-aniskip)).
- UI: Home with all four rails, Search with posters, the full show page, Watchlist,
  History, "Wrong show?", settings pages General, Playback, Players, Library, Privacy.
- ani-cli history import; library export and import.
- Features: F-HOME-1 to 4, F-SRCH-2, F-SHOW-1 to 4, F-LIB-1 to 5, F-PLAY-3 (VLC, Syncplay,
  custom command), F-PLAY-8, F-PLAY-12, F-PLAY-13, F-UI-1.

**Exit:** the app is pleasant to use daily on Linux with external mpv. With AniList
unreachable, search and playback still work.

**Where P2 stands (2026-12-27): built and checked by tests and by a built app on Linux, the
exit's first half is open.** Proven:

- Catalog, matching, limiter, image cache, AniSkip client: the tests of `crates/catalog`
  against a mock server. Tables and migrations, ani-cli history import, export and import:
  the tests of `crates/storage`. Skip segments, launch-only players, range play: the tests
  of `crates/player`, the media controls among them.
- The screens: their tests beside them, the pseudo-locale walk of `src/app/App.test.tsx`, and
  a look in `npm run dev:mock` at 960×600: every built screen in both themes and at 150 %
  text, and its other states in at least one theme. Buffering looks like playing on the
  now-playing bar; the spinner [02](02-screens-and-flows.md) names belongs to the in-window
  player, which is not built.
- "With AniList unreachable, search and playback still work": walked in a built app with
  AniList pointed at a closed port, a made-up engine pack and a real mpv.

Open, each needing a person:

- "Pleasant to use daily": some days of real use with external mpv.
- A real desktop with sound, a physical media key and desktop media panel, Syncplay, a
  custom command with a real program, the system's file dialogs for choosing a program, a
  screen reader, and the system theme changing while the app runs.

## P3. Downloads (M)

- `downloads`: jobs, queue, both tool drivers, naming, finish step, offline index, tray
  mode ([06](06-downloads.md)).
- UI: download dialog, Downloads screen (Queue, Library), settings pages
  Downloads and Notifications (its download switch), downloaded marks on the show page, offline playback.
- Features: F-DL-1 to 8, F-PLAY-9 (the parts that apply to local files).

**Exit:** a 24-episode batch downloads unattended with two in parallel, survives an app
restart in the middle, and plays offline. A full disk pauses the queue without losing
anything.

**Where P3 stands (2026-12-27): built, and the exit holds in tests against made-up tools; a
batch from the real source is open.** Proven:

- The batch: 24 episodes, two at a time, with the queue closed and opened again in the
  middle, each file in its place and nothing left over
  (`a_season_is_downloaded_two_at_a_time_across_a_restart` in `crates/downloads`, with a
  made-up resolve and fake download tools). What was running when the app was killed goes
  back into the queue: the tests of `crates/storage`.
- A full disk pauses the queue, blames no job and goes on after Resume, and a downloaded
  episode plays without the engine: the tests of `crates/downloads` and `crates/player`.
- The tray, closing with downloads running, the notification and the refusal to suspend:
  the tests of `src-tauri`, and a built app on Linux, off screen, with a private message
  bus, a made-up engine pack and stand-ins for the tray, the notification service and the
  login service.
- The review gate of [18](18-design-workflow.md#review-gates) for the Downloads screens, in
  `npm run dev:mock`: the queue, the library, the download dialog, the close question and
  both settings pages, in the dark theme, several of them also in the light theme at 150 %
  text. The download error texts were read for tone.

Open, each needing a person:

- A batch of 24 episodes from the real source with the real download tools, the app
  restarted in the middle, and the episodes then played with the network off.
- A real desktop: the tray icon under KDE Plasma and GNOME, the notification and the click
  on it, a suspend that is refused, the file manager, the folder dialogs, and delete with
  and without a trash.

## P4. Engine packs, updater, setup and Linux packaging (M) → Alpha

- `updates`: manifest fetch and verification, pack install and selection, revocation,
  pinning, the escape hatch ([12](12-updates.md)).
- Manifest tooling in `engine/manifest/`; key generation and storage procedure carried
  out for real.
- `tools`: managed installs for yt-dlp, ffmpeg, curl-impersonate.
- First-run setup; Engine, Tools and Advanced settings pages; health banner; diagnostics export.
- App updater wired; AppImage (with bundled mpv), `.deb`, `.rpm`, AUR packages
  ([11](11-platforms-and-packaging.md)).
- Third-party licence list generated; About screen; README with the disclaimer
  ([13](13-legal-and-distribution.md)).
- Tasks done by hand before publishing: settle the bundle identifier ([D1](17-decisions.md));
  put the questions in [13](13-legal-and-distribution.md#open-questions-for-a-lawyer) to
  a lawyer; decide on the mirror.
- Features: F-ENG-1 to 6.

**Exit:** a stranger on Linux downloads one AppImage and reaches a playing episode with
no terminal. A pack published through the real signing procedure reaches an installed app
and activates. **Tag 0.1.0 (alpha), beta update channel.**

## P5. Windows and macOS (M) → Beta

- Windows: shell runtime discovery and managed install (S3), named-pipe mpv control,
  managed mpv, job objects for subprocess trees, NSIS installer, portable zip, deep-link
  registration (links are ignored until P7).
- macOS: tool discovery without a login shell's `PATH`, IINA back end, managed mpv,
  universal build, ad-hoc signing, `.dmg`.
- Per-OS sleep inhibition, media controls, notifications, tray. The keychain comes with P7,
  which is the first to use it.
- The release checklist run on both.

**Exit:** the P4 exit criterion holds on Windows 11, Windows 10 and macOS (Apple Silicon
and Intel), with external mpv (or IINA). **Tag 0.5.0 (beta).**

## P6. In-window player (L, in three independent parts)

| Part | OS | Approach | Risk |
|---|---|---|---|
| 6a | Windows | libmpv with a window handle under a transparent WebView2 | Low: proven elsewhere |
| 6b | Linux | libmpv OpenGL render API into a GTK GL area under a transparent WebKitGTK view | Medium: known gotchas |
| 6c | macOS | libmpv render API into a layer under WKWebView | High: no example found |

Each part: the surface, the React player UI (shared; built once in 6a), mini player,
fullscreen, the start-up check and crash guard, bundling libmpv, making `embedded` the
default on that OS.

- Features: F-PLAY-1, F-PLAY-9, F-PLAY-10.

**Exit per part:** the in-window items of the release checklist pass on that OS, on at
least two GPU vendors. **Cut line:** if 6c's spike fails or the part overruns, macOS
ships 1.0 with external mpv and IINA only, as [01](01-product-scope.md#what-done-means-for-10)
allows. If 6b proves unreliable on some setups, it ships with the automatic fallback and
a setting, not as a blocker.

## P7. Trackers (M)

In this order, each usable alone: AniList, then MyAnimeList, then Kitsu.

- `trackers`: the trait, sync engine, queue, conflicts; one client at a time.
- Deep links and single-instance hand-off; sign-in flows and their fallbacks.
- UI: Trackers settings page, first-sync dialog, conflict dialog, sync popover.
- Tasks done by hand, not by an agent: register API clients; decide whether the build carries a MyAnimeList
  client ID at all.
- Features: F-TRK-1 to 4.

**Exit:** two machines signed in to the same AniList account stay in step through
AniList; an edit on a tracker's website reaches the other two trackers; revoking the MAL
client ID in a test build degrades as designed.

## P8. Controller UI and Steam Deck (M)

- Gamepad input in the host; input-mode switching; the spatial navigation manager on
  every screen; controller sizes; hint bar; on-screen keyboard
  ([14](14-i18n-and-accessibility.md)).
- Steam Deck: Gaming Mode detection, the install guide with pictures, the tracker
  sign-in note.
- Features: F-UI-3, and F-UI-2 completed.

**Exit:** the controller-only and Steam Deck sections of the release checklist pass.
If P8 comes before 6b, playback on the Deck is external mpv driven through controller
remote ([14](14-i18n-and-accessibility.md#input-modes)); P8 does not wait for the
in-window player.

## P9. Hardening → 1.0 (M)

- Accessibility pass to WCAG 2.2 AA; light theme polish; second-language review with at
  least one complete community translation.
- F-UI-5 new-episode notifications; F-UI-6 Discord presence.
- Performance budgets measured and met ([15](15-testing.md#performance-checks)).
- End-to-end flows in CI; the full release checklist on all tier 1 platforms.
- BSD build note; `CONTRIBUTING.md`; troubleshooting page.
- A real upstream source switch handled through a pack alone, as
  [01](01-product-scope.md#what-done-means-for-10) requires. If none happens during the
  beta, simulate one with a deliberately changed fake upstream on a test manifest.

**Exit:** the 1.0 definition in [01](01-product-scope.md#what-done-means-for-10).
**Tag 1.0.0, stable channel.**

## After 1.0 (not planned, listed so they are not forgotten)

- A self-hosted Flatpak bundle.
- Right-to-left layout.
- Remappable shortcuts and controller buttons.
- Importing files the user already has into the offline library.
- Android, only if upstream ever offers a machine interface or porting the scraping is
  explicitly accepted ([D4](17-decisions.md), [D8](17-decisions.md)).

## What can be cut without breaking the product

In the order to cut if time runs short: Discord presence; new-episode notifications;
Kitsu; the portable zip; the `.rpm`; MyAnimeList; the in-window player on macOS; light
theme; the in-window player on Linux. Never cut: engine packs and the escape hatch, the
first-run setup, translations scaffolding, keyboard operation.
