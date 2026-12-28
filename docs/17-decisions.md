# 17. Decisions

This is the record of what was decided for Moonreel, what the alternatives were, and why.
Every other document follows these decisions. If a document disagrees with this one, this
one wins and the other is a bug.

Decisions marked **Settled** were made on 2026-12-25 and are not reopened by an agent. One that
was changed since, with approval, says so and gives the date.
Decisions marked **Design** were made while writing the documents and can be changed
without re-opening the rest, as long as the change says so and updates this file.

## D1. Name: Moonreel (Settled)

Chosen from ten vetted candidates. `moonreel` was free on GitHub (by repository name),
npm, crates.io, PyPI and the AUR on 2026-12-25. Flathub was not checked.

- Binary and package name: `moonreel`.
- Deep-link scheme: `moonreel://`.
- Bundle identifier: `dev.moonreel.client` (**Design**). It names the per-user data folders,
  so changing it after the first release moves them for everyone. It does not end in
  `.app`, which Tauri warns about.

## D2. Audience and price: public, free (Settled)

Moonreel is for people who would not open a terminal. It is free, has no accounts of its
own, no telemetry and no monetisation of any kind (no sponsorship links, no donations).

## D3. Distribution: GitHub Releases and the AUR, unsigned (Settled)

- Source and unsigned builds on GitHub Releases, plus AUR packages.
- No app stores, no Flathub submission, no winget, no sponsorship platforms.
- SHA-256 sums are published for every file. The warning about an "unknown developer" that
  stood here concerned Windows and macOS only, and went with them on 2026-12-27
  ([D4](#d4-platforms-linux-x86-64-and-the-steam-deck-settled)).

Alternatives considered: signed and notarised builds with own package repositories;
submitting to stores; publishing under a separate identity with mirrors. Rejected because
signing puts the publisher's legal name on a binary that reaches unlicensed streams, stores
would refuse the app, and a separate identity lowers trust. See
[13-legal-and-distribution.md](13-legal-and-distribution.md).

## D4. Platforms: Linux x86-64 and the Steam Deck (Settled)

Changed, with approval, on 2026-12-27. Windows, macOS, Linux arm64, FreeBSD and NetBSD
were dropped before anything was published for them: one system that is really tested
instead of three of which two never were.

| Platform | Commitment |
|---|---|
| Linux x86-64, on any distribution | Prebuilt: an AppImage for all of them, `.deb`, `.rpm` and AUR packages |
| Steam Deck (SteamOS 3) | Named target: the Linux build plus a controller-friendly UI |
| Every other system or processor | Not supported: no build, no test, no code for it |
| Android, iOS, Ubuntu Touch | Non-goals (see [01-product-scope.md](01-product-scope.md)) |

Alternatives considered: desktop only; desktop now and Android later; Android from the
first release. Android was rejected because the ani-cli script cannot run inside an
Android app without bundling a shell toolchain, which pushes toward rewriting the
scraping natively (see D8).

## D5. Product shape: a local-first anime library & player wrapper (Settled)

Changed, with approval, on 2026-12-28. Moonreel pivoted from an `ani-cli` streaming front
end into a local-first anime library and player wrapper ("bring your own files"). Users
point Moonreel at their downloaded anime folders; Moonreel scans and recognizes seasons,
movies, OVAs and extras read-only, fetches rich metadata from AniList's public GraphQL
API, and presents a Miruro-inspired discovery and library interface (Spotlight Hero,
Continue Watching, My Library, Discover, Schedule, Show page with franchise/season
switcher, Watchlist and History).

## D6. Player: in-window and external, both (Settled)

Moonreel's own in-window player is the default once it exists. Any play can
instead go to external mpv, VLC, Syncplay or a custom command.

Changed, with approval, on 2026-12-27: IINA, a player for macOS, went with that system
([D4](#d4-platforms-linux-x86-64-and-the-steam-deck-settled)).

Alternatives considered: external only; in-window only (drops Syncplay and VLC, which
ani-cli supports).

## D7. Tracking: local first; optional AniList, MyAnimeList and Kitsu later (Settled)

Updated, with approval, on 2026-12-28. Local watch progress, history and watchlist are
implemented first alongside the local library. Optional two-way OAuth sync with AniList,
MyAnimeList and Kitsu remains a follow-up phase behind one tracker interface.

## D8. Media source: strictly read-only local folders, no ani-cli (Settled)

Changed, with approval, on 2026-12-28. All `ani-cli` integration (bridge scripts,
fallback mode, shims, signed engine packs and stream scraping) was removed. Users bring
their own local video files. `crates/library` scans user-configured root folders
strictly read-only (never renaming, moving or modifying files), parses real-world anime
release naming conventions, and matches groups to AniList via `crates/catalog`.

Detail: [04-local-library.md](04-local-library.md).

## D9. Toolkit: Tauri 2, React, TypeScript, Rust (Settled)

| | Tauri 2 + React + Rust (chosen) | Qt 6 + QML + MpvQt | Flutter + media_kit |
|---|---|---|---|
| In-window mpv, Windows | Proven: mpv draws under a transparent page | Proven | Proven |
| In-window mpv, Linux | Pattern exists (OpenGL into a GTK surface under the page), with reported problems | Proven, including Wayland | Proven |
| In-window mpv, macOS | No working example found | Unconfirmed for MpvQt | Proven |
| Prior experience | Daily stack | New (C++/QML) | New (Dart) |
| BSD | Unofficial builds | Native | Not supported |

Why Tauri: nine tenths of the app is in a stack already in daily use, and the risk is
confined to one component behind an interface, with external mpv as a working fallback.
The cost is accepted: the in-window player arrives later than external mpv.
Changed, with approval, on 2026-12-27: that cost was "one OS at a time" while there was more
than one ([D4](#d4-platforms-linux-x86-64-and-the-steam-deck-settled)).

Dropped: Electron with a browser video element (no mpv, so referers, separate audio and
subtitles need re-engineering; about 90 MB installs), and pure-Rust GUI toolkits (too
immature for a poster-heavy UI).

## D10. Downloads: none — user brings their own files (Settled)

Changed, with approval, on 2026-12-28. The built-in `yt-dlp`/`ffmpeg` download queue was
removed along with `ani-cli` ([D8](#d8-media-source-strictly-read-only-local-folders-no-ani-cli-settled)).
Moonreel indexes files the user already downloaded instead of downloading streams itself.

## D11. Updates: app releases only (Settled)

Changed, with approval, on 2026-12-28. Signed engine packs and the untested script escape
hatch were removed with `ani-cli`. Only optional app updates from GitHub Releases remain.

## D12. Licence: GPL-3.0-or-later (Settled)

Kept as GPL-3.0-or-later, compatible with linking ordinary GPL builds of `libmpv` for the
planned in-window player.

## D13. Visual direction: Moonlit palette in a Miruro-inspired layout (Settled)

Updated, with approval, on 2026-12-28. Keeps the Moonlit palette (blue-black night
background, pale moon-gold accent, soft corners, pill-shaped controls, Manrope typography)
while adopting a Miruro-inspired layout and subsite structure: full-bleed Spotlight Hero,
dedicated **My Library**, **Discover**, **Schedule**, **Watchlist** and **History**
subsites, instant local-availability badges on catalog cards, and a franchise/season
switcher on the Show page. See [`DESIGN.md`](../DESIGN.md) and
[18-design-workflow.md](18-design-workflow.md).

## D14. Translations: translatable from day one (Settled)

All user-visible strings live in a translations folder. English ships first; more
languages follow. See [14-i18n-and-accessibility.md](14-i18n-and-accessibility.md).

## D15. Storage layer: sqlx (Settled)

SQLite is reached through `sqlx` 0.9, with its runtime query functions and a pool of one connection for writes.

Chosen over `rusqlite`, which the first draft of these documents named. `rusqlite` is
simpler and synchronous, but every call would have to be moved onto a blocking thread.
The cost accepted: a larger dependency, and async code in the storage crate. Details in
[07](07-data-and-storage.md#database) and [19](19-stack.md#rust).

## D16. Interface building blocks: Base UI (Settled)

Dialogs, menus, selects, comboboxes, tooltips and similar parts are built on Base UI
(`@base-ui/react`), a library with behaviour and no styles. Each part is wrapped once in
`src/components/ui/` and styled only with Moonreel's tokens, so `DESIGN.md` still decides
how everything looks.

Chosen over writing every primitive by hand. Moonreel
has to work from a keyboard, a controller and a screen reader
([14](14-i18n-and-accessibility.md)), and focus traps, typeahead and dismissal rules are
the slowest part of a component set to get right. Also considered: Radix and React Aria
Components. Details in [19](19-stack.md#frontend).

## D17. Typed IPC: generated types, checked names, hand-written wrappers (Settled)

The TypeScript types for everything that crosses IPC are generated from the Rust types
with `ts-rs`. The list of command names is generated from the handler list and checked by
a test. The wrappers in `src/api/` are written by hand
against both, and the build fails when a command and its wrapper do not match.

Chosen over `tauri-specta`, which would generate the wrappers too: its version 2 was
still a release candidate on 2026-12-25. Also chosen over
writing payload types by hand, which lets the two sides drift without a build error.
Details in [19](19-stack.md#typed-ipc).

## D18. Agent skills: the project's own, plus pinned ones from outside (Settled)

Coding agents load skills: short instruction files for one kind of task. Moonreel has
seven of its own in `skills/<area>/<name>/SKILL.md`. They carry this project's rules and
are listed in [`AGENTS.md`](../AGENTS.md).

Seven more come from outside, pinned by commit and content hash in `skills-lock.json`.
Six of them were chosen from sixteen that were read in full on 2026-12-25 (others were
dropped at a first scan), and `deslop-ui` was added directly; it was read in full the
same day.

| Skill | From | Used for | Where it does not apply here |
|---|---|---|---|
| `break-ui` | emilkowalski/skills | Feeding a finished component or screen realistic worst-case data and reporting what breaks | Its data switch lives in the gallery and the mock fixtures, never in a release build |
| `review-animations` | emilkowalski/skills | A strict review of motion. Its front matter keeps it from loading by itself, so ask for it by name | It suggests blur to hide a crossfade; `DESIGN.md` forbids blur |
| `deslop-ui` | gwevans/skills | Keeping text and decoration down to what the user needs | It prefers logos to brand names, which [13](13-legal-and-distribution.md#licence) rules out for the services Moonreel connects to. It bans every gradient, where `DESIGN.md` allows slight gradients between neighbouring surface tokens (an exception approved on 2026-12-26) and artwork to fade into the page (approved on 2026-12-27). It bans `a · b` separators, and so does Moonreel ([G68](#design-decisions-changeable), approved on 2026-12-27); sketches in [02](02-screens-and-flows.md) and screens that still have them change when they are next reworked |
| `vercel-composition-patterns` | vercel-labs/agent-skills | Compound components instead of boolean props | Some examples use React Native components; only the patterns apply |
| `react-router` | remix-run/react-router | The router's own guidance | Route loaders and actions are not used for data from the host ([G43](#design-decisions-changeable)). Framework mode and server rendering are not used |
| `rust-best-practices` | apollographql/skills | General Rust style | Its examples put tests in an inline module, which Moonreel never does. Its table of which pointers are `Send` and `Sync` is too simple to rely on. Its front matter asks for `cargo`, `rustc`, `rustfmt` and `clippy` commands, and reading and writing files, to be allowed without a prompt |
| `github-actions-hardening` | github/awesome-copilot | A review-only checklist for workflow files | |

All seven are instructions only: Markdown files, no scripts, and none fetches its
instructions when it runs. A project skill wins where one of them disagrees with it, and none of them outranks
live documentation on how a library works ([G49](#design-decisions-changeable)).

Turned down, with the reason:

| Skill | Why not |
|---|---|
| `tauri-v2` (nodnarbnitram/claude-code-extensions) | Its updater reference carries settings from Tauri 1 |
| `impeccable` (pbakaus/impeccable) | Not instructions only: its launcher script downloads a prebuilt program and runs it, and that program can write hooks into the agent's settings |
| `web-design-guidelines` (vercel-labs/agent-skills) | Generic web interface rules that `DESIGN.md` and the project skills already cover. Older versions fetched their rules from the network at run time; the current one no longer does |
| `accessibility` (addyosmani/web-quality-skills) | States the large-text contrast threshold as 18 px and 14 px bold where WCAG gives 18 pt and 14 pt bold |
| `vercel-react-best-practices` (vercel-labs/agent-skills) | About a quarter of its 70 rules are Next.js or server rendering; the rest is general performance advice that live documentation gives |
| `tailwind-design-system` (wshobson/agents) | Brings a token scheme of its own, which would compete with `DESIGN.md` |
| `rust-async-patterns` (wshobson/agents), `vitest` (antfu/skills), `emil-design-eng` (emilkowalski/skills), `interface-review` and `better-motion` (jakubkrehel/skills), and reference collections for TanStack Query and i18next | Generic: they repeat what live documentation or the project skills already give |

A third-party skill is turned down when it downloads or runs a program, installs hooks
or changes agent settings, fetches its instructions at run time, states facts that are
wrong for this stack, or only repeats live documentation. How one is added is in
[19](19-stack.md#agent-skills).

## Design decisions (changeable)

| # | Decision | Why | Where |
|---|---|---|---|
| G1 | ani-cli is used for three things only: search, episode lists, resolving stream links | Everything else needs data or control ani-cli does not expose | 04 |
| G2 | Moonreel runs yt-dlp and ffmpeg itself, with ani-cli's arguments, instead of `ani-cli -d` | A queue with pause and progress is impossible through `-d` | 06 |
| G3 | Intro and outro skipping reads the AniSkip API directly, not the ani-skip script | The script is mpv-Lua only | 05, 08 |
| G4 | Airing times come from AniList, not from ani-cli's scrape of animeschedule.net | One fewer scraped site; AniList already gives it | 08 |
| G5 | Watch-together is launching Syncplay; Moonreel builds none of its own | Parity with ani-cli at near-zero cost | 05 |
| G6 | Chromecast is covered by the custom player command (the way ani-cli uses catt) | Same | 05 |
| G7 | ani-cli's own history file is offered for import once at first run, and can be imported again on request in settings; write-back is an off-by-default setting | Never change a user's terminal history silently | 07 |
| G8 | Subtitles and dub are English only | That is all ani-cli offers | 01 |
| G9 | Adult-flagged titles are filtered out of catalog queries; there is no setting in 1.0 | Keeps a public app conservative by default | 08 |
| G10 | Dropped on 2026-12-27 with Windows ([D4](#d4-platforms-linux-x86-64-and-the-steam-deck-settled)). It was about the shell to use there | | |
| G11 | Other tools (yt-dlp, ffmpeg, external mpv, curl-impersonate) prefer system copies; missing ones are offered as per-user downloads pinned by checksum in the signed manifest. Exception: mpv is never downloaded (package manager, Flatpak, or the copy inside the AppImage) | Small installers, no admin rights, verifiable | 11 |
| G12 | The upstream script is not stored in Moonreel's git repository; CI and the app fetch it from upstream by commit and checksum | The repository then contains no scraping code except the bridge | 12, 13 |
| G13 | No scheduled job on public CI runs the engine against the source site; the live check is run by hand | Avoids drawing attention to the repository and loading the site from shared infrastructure | 15 |
| G14 | Build order: external mpv and Linux first; then catalog and library; downloads; engine packs and Linux packaging; the beta; in-window player; trackers; controller UI; 1.0 | Every phase ends in something usable, and the riskiest piece is never on the critical path | 16 |
| G15 | New-episode notifications (while the app is open) exist but are off by default. There is no Discord presence, which was planned at first | Notifications poll, so they are opt-in only. A presence would tell others what is being watched | 01, 09 |
| G16 | A tray icon exists only while Moonreel goes on without its window for its downloads: while they continue, while they are paused from the tray, and for the short wait on the notification about them | No permanent background process | 06 |
| G17 | Secrets (tracker tokens) go in the OS keychain, with a permission-restricted file as fallback | Steam Deck's Gaming Mode may have no keychain service | 07 |
| G18 | Launch-only players (VLC, Syncplay, custom) mark an episode watched from elapsed time, and ask when unsure | They report nothing back | 05 |
| G19 | In-window player ignores the user's `mpv.conf` unless a setting turns it on | A user config can break embedding | 05 |
| G20 | The docs describe one profile per install | Multiple profiles multiply every table and sync rule | 01 |
| G21 | The AppImage carries its own mpv (executable and libmpv) | One file must be enough on a Steam Deck, whose system is read-only | 11 |
| G22 | Show titles default to English, falling back to romaji, then native | The audience is people new to this; a setting covers the rest | 09 |
| G23 | Gamepads are read by the Rust host, not the WebView | Gamepad support differs from WebView to WebView; the host behaves the same on every distribution | 14 |
| G24 | Controller mode has Moonreel's own on-screen keyboard | Text entry must not depend on Steam or the desktop | 14 |
| G25 | The engine manifest is signed on the maintainer's machine only; the app carries a current and a spare public key | The manifest decides which shell script runs for every user; signing is a deliberate act, and a spare allows rotation without a gap | 12 |
| G26 | Before 1.0, updates come from a "beta" endpoint file on a branch; from 1.0, from the latest stable release | GitHub's "latest release" skips pre-releases | 12 |
| G27 | Tools Moonreel installs are downloaded from their own release pages, not re-hosted | No redistribution duties for them, and users can see where files come from | 11, 13 |
| G28 | The source site is not named in the UI or any public text; the provider key appears only where code needs it | Keeps the project's public face about the client, not the site | 13 |
| G29 | The provider's recorded pages used to test the real script offline are kept out of the public repository | They are a third party's content | 15 |
| G30 | No community space (chat server, forum) is run by the project before 1.0 | Each is another place to moderate | 13 |
| G31 | Sub or dub is passed to every engine call, but a pack declares whether it changes search and episode lists (`mode_scope`); with ani-cli 5.2.4 it only changes link resolving | Read at source: the script's search and episode functions take no mode. A future provider may differ, and the UI must not offer a switch that does nothing | 04, 02 |
| G32 | "Exact match only" is a filter Moonreel applies to engine results, never the script's own exact mode | The script's exact mode is an environment switch in its interactive part, which bridge mode does not run; one rule in Rust behaves the same in both modes | 04 |
| G33 | The resume question is asked on the page where Play was pressed, before a session starts, for every player | One behaviour for all back ends; an external player cannot show Moonreel's dialog | 02, 05 |
| G34 | Closing the window while mpv is under Moonreel's control hides the window instead of quitting; launch-only players do not keep Moonreel alive | Position saving, skipping and auto-next need the host running; a launch-only player needs nothing from it | 02, 05 |
| G35 | A show that could not be matched can be played at once, but is identified (one engine call) before it is downloaded, added to the watchlist or marked watched | Library, tracker and file naming all key on the AniList ID; playing already reveals it | 08, 07 |
| G36 | Removing a show locally while keeping it on a tracker leaves a marker on the link, so sync does not bring it back | Without it the next pull would undo the removal | 08, 07 |
| G37 | A gamepad drives Moonreel only while its window has focus, except a "controller remote" for an external player, on by default only in Steam's Gaming Mode | On a desktop the same buttons belong to whatever is in front; on the Deck nothing else can pause the player | 14, 09 |
| G38 | Downloads use 8 connections per job by default (ani-cli uses 16) | Two jobs run at once, so the default total equals one ani-cli download | 06, 09 |
| G39 | The AniList client identifier is committed; the MyAnimeList one is a build-time CI secret, so source builds hide MAL's built-in sign-in. Users can enter their own AniList or MAL client ID in settings | AniList's ID is public in every sign-in URL; MAL's agreement asks for its ID to be kept confidential; a source build must still be usable | 08, 11 |
| G40 | The source is never asked on a timer: new-episode notices come from AniList airing times, and batch resolves run at most two at once, a second apart | The anti-goal "do not hammer the source" has to hold for background features too | 01, 04, 09 |
| G41 | Every path the user picks is chosen in an OS dialog opened by the Rust host; no command accepts a path from the frontend | Keeps the WebView unable to name a file to read or write | 03 |
| G42 | The update banner has one button and a "What's new" link; "Skip this version" lives in the dialog behind the link | One banner pattern for the whole app: one primary action, at most one link | 02, 12 |
| G43 | Routing is React Router in data mode with a hash router, created once outside the React tree. Route loaders and actions are not used for data from the host | Hash history needs no server fallback under Tauri's custom protocol. TanStack Query already owns everything read from the host, and two caches would disagree | 03, 19 |
| G44 | No `@tauri-apps/plugin-*` package is installed in the frontend: dialogs, updates, notifications and opening links are Rust commands | The WebView then needs no plugin permissions. This extends G41 | 19 |
| G45 | TypeScript, CSS, JSON and Markdown are formatted by Prettier with the Tailwind class-order plugin. `docs/`, `skills/` and `DESIGN.md` are left out: Prettier pads their long table cells until nobody can read them | A new codebase written mostly by agents has no surrounding code to match | 19 |
| G46 | Logs are one file per day, the newest seven kept, instead of five files of 2 MB | The logging crate rotates by time only. A size-based writer would be code of our own for no gain | 03, 07, 10, 19 |
| G47 | `npm run dev:mock` runs the whole interface in a browser against fixtures, and component tests use the same fixtures | Agents, design review and contributors without the system packages can see every screen and state | 15, 19 |
| G48 | Dependencies: lock files honoured, licences limited in CI to a GPL-compatible list, one TLS stack, crates from crates.io only, CI actions pinned by commit | A public GPL app that downloads and runs tools must be able to show what is in it | 13, 19 |
| G49 | A third-party skill is pinned only after it has been read in full at a fixed commit. Its API examples never outrank live documentation, and a project skill wins where the two disagree | A skill is instructions an agent will follow, so an unread one is unreviewed code. Of seventeen read, seven were kept (D18) | 18, 19 |
| G50 | Migrations are run by Moonreel's own runner over `PRAGMA user_version`, not by sqlx's migrator, and the copy made before a migration uses `VACUUM INTO` | Keeps the version rule in 07. `VACUUM INTO` gives one consistent file whatever the state of the write-ahead log | 07 |
| G51 | No crate in `crates/` depends on `tauri`. What a crate needs from the window or the app arrives as a parameter or through a trait the host implements | Every rule can then be tested without a window, and the host stays glue. Taken from reading the agent files of other large Tauri apps | 03 |
| G52 | TLS uses aws-lc-rs, through reqwest's `rustls` feature, and no second TLS crypto library is built | rustls deprecated its ring provider because it has no post-quantum key exchange. The cost is C code to compile | 11, 19 |
| G53 | Changes are written by hand in one `CHANGELOG.md`, which is built into the app; the release notes and the "What's new" page are taken from it | One text for three places. It works offline. Generated from commits, it would be full of technical lines | 02, 12 |
| G54 | Node is pinned to the newest long-term line, and `@types/node` to the same major version | Node runs only the build, the tests and the scripts, so nothing of it reaches a user and the newest line costs little. Types of a newer line would allow calls that the pinned Node does not have | 11, 19 |
| G55 | Dates and time zones come from `jiff`, not `chrono` | RustSec marks `chrono` as unmaintained (RUSTSEC-2026-0543), which fails `cargo deny`. `jiff` is one of the two replacements the advisory names, and it reads the system's time zone itself, which is what the season lists need | 19 |
| G56 | When a show's AniList ID is corrected, all its rows move in one transaction. Where both IDs have a row the newest wins, but watched marks, history rows and notes of both are kept, an address the user chose beats a newer one, and `completed` or `dropped` under the right ID survives a `watching` from the wrong one. What was completed by the wrong show's episode count is judged again by the right one's | A wrong guess must not cost the user anything. Playback cannot tell which ID an older mark was meant for, and a mark too many is easier to take away than a lost one is to find | 07, 08 |
| G57 | A corrected match takes along only what came with the guess. If the wrong ID has a verified address at any source, a chosen one at another source, a library, history, progress or download row older than the guess, or rows that an import brought under it, its rows stay and only the address moves. The same holds when the user changes a match again: what the new show had of its own never moves with it | Rows from before the guess belong to the show the user meant, such as one planned from Home. Moving them would lose that show for the user, while leaving a little new progress behind costs one episode's mark | 07, 08 |
| G58 | A download that needs ffmpeg is refused when the proxy in force is not an `http://` one. It never connects directly instead, and is not retried | ffmpeg ignores every other kind of proxy without a word. Somebody who has set a proxy must not be connected past it, and an error can be read where a leak cannot | 06, 09, 10 |
| G59 | A finished download is checked before it is placed, and nothing the user has is lost by it without their word: a file with the same name is neither overwritten nor taken over, a file that has no trash to go to is not deleted, and an episode that is too short is kept only on request and stays marked as possibly incomplete. The other version (sub for dub) is offered and never switched to, for downloads and for playing | The expected length can be wrong, so a good short episode must be possible to keep, but nobody should take a broken one for whole. A wrong file or version is noticed late, often without a connection | 02, 05, 06, 07 |
| G60 | The engine manifest is one file: the signature, an empty line, the JSON. Both keys are Ed25519 | Two files are cached apart for minutes on the way, so after every new list some apps would report a bad signature, and that message has to stay rare enough to be believed. The signing tool now makes another kind of key unless told otherwise, which the verifier in use does not read | 12, 07 |
| G61 | A new engine pack is tested at the source only behind something the user does: a click, or their next use of the source, which the queue, retries and the automatic next episode are not. Until then a working pack stays. One that does not work is replaced without a test | Testing at every check would ask the source on a timer (G40), from every installation at once after each new list | 04, 12 |
| G62 | A list signed with the spare key retires the current one on that installation, whatever number the current key has used. In the next app version the spare key is the current one, beside a new spare | Otherwise a stolen key would stay valid until each user updates the app, or could lock everybody out with the highest number. One published file has one signature, so old and new versions have to share a key | 12 |
| G63 | A build has both manifest keys or none. Without them it trusts no list and sends no request; a build that is published fails without them | There is no development key that could end up in a release. Everybody can build the app, and such a build runs its bundled pack | 12 |
| G64 | A banner with a warning of the project goes before the engine's health banner, and its other notices after it | The project can know that the source is down for everyone, and then nothing the health banner offers helps. A piece of news must not hide a broken engine | 02, 12 |
| G65 | A pinned tool version is at least 14 days old, except for a security fix. ffmpeg is the GPL build with shared parts, from the last build of a month; for a security fix a build of the running month may be pinned for the two weeks until it is deleted, and is renewed before that. A copy of the system comes before Moonreel's own. "Site protection help: off" switches off Moonreel's copy and one chosen by hand, not one of the system. yt-dlp and ffmpeg are not removed while downloads run | A release that was tampered with is usually noticed within days, and nothing here needs the newest. With shared parts it takes a third of the space, and its project keeps only those builds. A known hole is worse than a pin that has to be renewed soon. The script finds a copy of the system by itself, so hiding it would mean changing the user's `PATH`. A download that loses its program fails without a reason the user could see | 09, 11, 12 |
| G66 | Navigation is two solid bars that float over the content at the top, in place of a rail: the pages in one; search, downloads and Settings in the other | Posters and artwork get the whole width, and search stands beside the pages. Solid, because blur is slow on a Steam Deck and breaks the transparent player region | DESIGN.md, appendix B (S24) |
| G67 | Controls of one line are pills; cards, posters, menus and dialogs have larger corners; fields of several lines do not become pills | The shape tells what can be pressed from what only holds things, and needs no colour for it | DESIGN.md |
| G68 | Facts about one thing stand apart by spacing, not by dots or other separator characters | Spacing separates as well and adds nothing to read | DESIGN.md, 02, 14 |
| G69 | Home begins with a Miruro-inspired Spotlight Hero (with manual spotlight switcher across Continue Watching and top trending/airing shows with high-res banners). Auto-advancing carousels remain avoided | Surfaces what is ready to watch or trending with cinematic artwork while keeping user control | DESIGN.md, 02 |
| G70 | Local library folders are strictly read-only: scanning and playback never rename, move, create or delete files in user media roots | Preserves torrent seeding and personal folder organization | 04, 01 |
| G71 | AniList GraphQL is the primary metadata API (with `idMal` included for AniSkip) | Public read access with no secret keys, GraphQL batching, wide banner art, and first-class franchise relations | 04, 08 |
| G72 | Multiple local files may exist for the same `(anilist_id, episode)` (e.g. alternate cuts such as `S01E10.mkv` and `S01E10 - color.mkv`) | Real-world anime releases ship alternate cuts and revisions; a unique constraint on `(anilist_id, episode)` would drop valid files | 04, 07 |
| G73 | `crates/engine`, `crates/downloads`, `engine/`, managed tool downloads and `ani-cli` history sync are retired (2026-12-28 pivot); earlier G-entries referring to them (G1, G2, G7, G8, G11–G13, G16, G25, G27–G29, G31, G32, G38, G40, G58–G65) are superseded | Simplifies architecture, supply chain and maintenance around local media playback | 03, 04 |
