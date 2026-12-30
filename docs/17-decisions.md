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
would refuse the app, and a separate identity lowers trust. The reason about unlicensed
streams is older than the change of 2026-12-28
([D8](#d8-media-source-strictly-read-only-local-folders-no-ani-cli-settled)): Moonreel no
longer reaches any, and the decision stands as it is. See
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
movies, OVAs and extras read-only, and fetches rich metadata from AniList's public GraphQL
API.

Changed, with approval, on 2026-12-29: the interface is a cinema layout
([D13](#d13-visual-direction-moonlit-palette-in-a-cinema-layout-settled)). A billboard and
rows lead to what is on disk and to what is worth finding, and each show has a page of its
own. What it consists of is in [01](01-product-scope.md#feature-list).

## D6. Player: in-window and external, both (Settled)

Moonreel's own in-window player is the default. Any play can instead go to external mpv,
VLC, Syncplay or a custom command.

Changed, with approval, on 2026-12-27: IINA, a player for macOS, went with that system
([D4](#d4-platforms-linux-x86-64-and-the-steam-deck-settled)).

Alternatives considered: external only; in-window only (drops Syncplay and VLC, which
ani-cli supports).

## D7. Tracking: local first, with optional AniList and MyAnimeList sync (Settled)

Watch progress, history and the watchlist are kept on this computer, and everything works
without an account. Sync with AniList and with MyAnimeList is optional and exists, behind
one tracker interface.

Changed, with approval, on 2026-12-29: both are to be integrated as far as their APIs allow
and [G82](#design-decisions-changeable) permits, and Kitsu is not planned as a tracker. It
stays the source of episode titles and synopses. Its sign-in needs a form for the password,
which no other service asks Moonreel to handle.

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
in-window player.

## D13. Visual direction: Moonlit palette in a cinema layout (Settled)

Changed, with approval, on 2026-12-29. The layout is the one people know from watching films
at home: a billboard, rows of cards, a preview of a card, a title page with tabs, and a bar
that is clear over artwork. The face is Moonreel's own: the Moonlit palette (blue-black
night background, pale moon-gold accent), square shapes with slightly rounded corners, Manrope and
the cat mark.

The shapes were changed, with approval, on 2026-12-30: controls were pills before, and cards
and dialogs had larger corners.

What is taken over is how such a layout works. The look of another service is not: no red on
black, and nobody else's letterforms, sounds, artwork or names. That is their trade dress,
and [13](13-legal-and-distribution.md) rules out resembling them.

Before: a Miruro-inspired layout with a page for each purpose, decided on 2026-12-28. Its
pages and its badges for what is on disk stay.

See [`DESIGN.md`](../DESIGN.md) and [18-design-workflow.md](18-design-workflow.md).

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
six of its own in `skills/<area>/<name>/SKILL.md`. They carry this project's rules and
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

An entry that begins with *Planned* is decided and not built. [16](16-roadmap.md) says at
which stage it comes, and until then the app is as the other documents describe it. The word
goes in the change that builds it. A missing number is in the
[table of what was retired](#retired-design-decisions).

| # | Decision | Why | Where |
|---|---|---|---|
| G3 | Intro and outro skipping reads the AniSkip API directly, not the ani-skip script | The script is mpv-Lua only | 05, 08 |
| G4 | Airing times come from AniList, not from ani-cli's scrape of animeschedule.net | One fewer scraped site; AniList already gives it | 08 |
| G5 | Watch-together is launching Syncplay; Moonreel builds none of its own | Parity with ani-cli at near-zero cost | 05 |
| G6 | Chromecast is covered by the custom player command (the way ani-cli uses catt) | Same | 05 |
| G9 | Adult-flagged titles are filtered out of catalog queries; there is no setting in 1.0 | Keeps a public app conservative by default | 08 |
| G14 | Build order, changed on 2026-12-29: first what can lose data on a tracker, then what the change of 2026-12-28 left behind in code and documents, the design system and speed, the interface, the accounts, and a last pass over all of it | People's lists come before looks, and no screen is rebuilt on code that is about to go | 16 |
| G15 | New-episode notifications (while the app is open) exist but are off by default. There is no Discord presence, which was planned at first | Notifications poll, so they are opt-in only. A presence would tell others what is being watched | 01, 09 |
| G17 | Secrets (tracker tokens) go in the OS keychain, with a permission-restricted file as fallback | Steam Deck's Gaming Mode may have no keychain service | 07 |
| G18 | Launch-only players (VLC, Syncplay, custom) mark an episode watched from elapsed time, and ask when unsure | They report nothing back | 05 |
| G19 | In-window player ignores the user's `mpv.conf` unless a setting turns it on | A user config can break embedding | 05 |
| G20 | The docs describe one profile per install | Multiple profiles multiply every table and sync rule | 01 |
| G21 | The AppImage carries its own mpv (executable and libmpv) | One file must be enough on a Steam Deck, whose system is read-only | 11 |
| G22 | Show titles default to English, falling back to romaji, then native | The audience is people new to this; a setting covers the rest | 09 |
| G23 | Gamepads are read by the Rust host, not the WebView | Gamepad support differs from WebView to WebView; the host behaves the same on every distribution | 14 |
| G24 | Controller mode has Moonreel's own on-screen keyboard | Text entry must not depend on Steam or the desktop | 14 |
| G26 | Before 1.0, updates come from a "beta" endpoint file on a branch; from 1.0, from the latest stable release | GitHub's "latest release" skips pre-releases | 12 |
| G30 | No community space (chat server, forum) is run by the project before 1.0 | Each is another place to moderate | 13 |
| G33 | The resume question is asked on the page where Play was pressed, before a session starts, for every player | One behaviour for all back ends; an external player cannot show Moonreel's dialog | 02, 05 |
| G34 | Closing the window while mpv runs in a window of its own under Moonreel's control hides the window instead of quitting; a video inside the window ends with it, and launch-only players do not keep Moonreel alive | Position saving, skipping and auto-next need the host running; a launch-only player needs nothing from it. A video inside a hidden window could be neither seen nor paused, and a paused one would keep the app in memory for good | 02, 05 |
| G36 | Removing a show locally while keeping it on a tracker leaves a marker on the link, so sync does not bring it back | Without it the next pull would undo the removal | 08, 07 |
| G37 | A gamepad drives Moonreel only while its window has focus, except a "controller remote" for an external player, on by default only in Steam's Gaming Mode | On a desktop the same buttons belong to whatever is in front; on the Deck nothing else can pause the player | 14, 09 |
| G39 | The AniList client identifier is committed; the MyAnimeList one is a build-time CI secret, so source builds hide MAL's built-in sign-in. Users can enter their own AniList or MAL client ID in settings | AniList's ID is public in every sign-in URL; MAL's agreement asks for its ID to be kept confidential; a source build must still be usable | 08, 11 |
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
| G57 | A corrected match takes along only what came with the guess. If the wrong ID has a verified address at any source, a chosen one at another source, a library, history, progress or download row older than the guess, or rows that an import brought under it, its rows stay and only the address and the folders of the library move. The same holds when the user changes a match again: what the new show had of its own never moves with it | Rows from before the guess belong to the show the user meant, such as one planned from Home. Moving them would lose that show for the user, while leaving a little new progress behind costs one episode's mark | 07, 08 |
| G66 | Navigation is one bar over the content at the top: the mark and the pages, then search, a bell with the notifications and a menu with the accounts and Settings. It is clear over artwork and turns solid once the page has scrolled. It is never blurred | Posters and artwork get the whole width, and search stands beside the pages. No blur, because blur is slow on a Steam Deck and breaks the transparent player region | DESIGN.md, 02, appendix B (S24) |
| G67 | Controls, cards, posters and menus are square with corners of 6 px, dialogs 8 px, small things inside others 4 px. Only radio buttons and the dot for something new are round (changed on 2026-12-30; controls were pills) | One shape for everything is calmer and fits the posters. What can be pressed is told by its fill, its outline or its place; a square radio button would look like a checkbox | DESIGN.md |
| G68 | Facts about one thing stand apart by spacing, not by dots or other separator characters | Spacing separates as well and adds nothing to read | DESIGN.md, 02, 14 |
| G69 | Home begins with a billboard of up to six shows, the first being the one that is being watched if it is on disk. It changes only when asked to. Nothing plays by itself, and a trailer opens in the default browser | It shows what is ready to watch, and the user keeps control. The security policy of the page allows no frames and no media, a trailer inside the app would contact its host at every visit to Home, and video under rows is slow on a Steam Deck | DESIGN.md, 02 |
| G70 | Local library folders are strictly read-only: scanning and playback never rename, move, create or delete files in user media roots | Preserves torrent seeding and personal folder organization | 04, 01 |
| G71 | AniList GraphQL is the primary metadata API (with `idMal` included for AniSkip) | Public read access with no secret keys, GraphQL batching, wide banner art, and first-class franchise relations | 04, 08 |
| G72 | Multiple local files may exist for the same `(anilist_id, episode)` (e.g. alternate cuts such as `S01E10.mkv` and `S01E10 - color.mkv`) | Real-world anime releases ship alternate cuts and revisions; a unique constraint on `(anilist_id, episode)` would drop valid files | 04, 07 |
| G73 | `crates/engine`, `crates/downloads`, `engine/`, managed tool downloads and `ani-cli` history sync are retired (2026-12-28 pivot), and with them the entries that referred to them, which are in the [table of what was retired](#retired-design-decisions) | Simplifies architecture, supply chain and maintenance around local media playback | 03, 04 |
| G74 | Posters (2:3) stay the main card. A 16:9 card is used only where a real frame exists: for episodes on disk | AniList has covers and very wide banners, and nothing in 16:9. A cropped banner is a bad picture. A folder without a show has no cover, so its poster under "Unmatched" is the middle of a frame of its first episode | DESIGN.md, 02 |
| G75 | The show page stays a route. "More info" on a preview opens a dialog for a quick view, with a link to the page | Links, Back and the focus of a controller stay simple. A page that is also a dialog needs a second model of the history | 02 |
| G76 | The smallest window is 640×480. There are five layout classes, by the width of the content and measured in rem | Tiled windows and half screens are common on Linux. Measured in rem, the classes also follow the text size the user has set | DESIGN.md, 02 |
| G77 | A row shows whole cards and a part of the next one. A grid fills its width with cards between a smallest and a largest width | A card that is cut says that there is more, without an arrow. No width is left over as a gap | DESIGN.md |
| G78 | The buttons on a preview are the kind for use over video, never gold. The rule of one gold button in a view stays | Otherwise every card under the pointer would put a second gold button on Home | DESIGN.md |
| G79 | The local database stays the hub, and trackers mirror it. With two accounts one is the primary: its score format, custom lists and profile are the ones shown | Each fact is decided in one place. The three-way comparison of the sync works this way already | 08 |
| G80 | Notes are sent to a tracker only after the user turns that on | The dialog says that notes are kept only on this computer, and people have written them believing that | 08, 09 |
| G81 | Adult-flagged titles stay hidden, whatever a connected account allows (G9 holds) | A public app stays conservative, and signing in must not change that without a word | 08 |
| G82 | What a tracker offers socially is read, and written only by single taps: a like, a favourite, a vote on a recommendation. Whom the user follows is shown and not changed. No text is posted: no replies, messages, reviews or forum entries | Moonreel is a library, and AniList's terms rule out a competing service | 08, 01 |
| G83 | The interface gets no library for animation, charts, carousels or dragging. Bars and heat maps are plain elements. A new crate has to pass the checks for a new dependency | Each would add to what is loaded at every start, for something the platform can do. It also keeps G44 | 19 |
| G84 | The documents describe the app as it is, and change in the same commit as the code. What is still to come stands in the roadmap, as `planned` in the feature list, and as *Planned* in this table and in `DESIGN.md`, and nowhere else. `DESIGN.md` is among them since 2026-12-30: the look of a component is settled there before it is built | A document that is known to be wrong is worse than a missing one, and a promise that reads like a fact is wrong | 01, 16, DESIGN.md |
| G85 | Limits on the size of what is built are checked in CI. Limits on time and memory are measured by a script and written down for each release. Only those that count something make it fail | A shared CI machine cannot time a frame honestly | 15, 19 |
| G86 | One original of each picture is kept, the largest AniList has, and the host makes the narrower ones from it with the `image` crate, as JPEG | Decoding a poster of 460 px for a card of 148 px costs time and memory on every card. AniList's own smaller cover is a second download and still not the size of the card. WebP would be smaller, and the crate writes it without loss only | 03, 07, 19 |
| G87 | WebKit is told to keep a moderate number of resources in memory (`CacheModel::DocumentBrowser`), not as many as a web browser | Leaving a grid of 2,000 shows gives back 200 to 300 MB more, and scrolling is no slower. A picture that is needed again comes from this computer | 03, 15, 19 |
| G88 | A list of AniList also brings the start of the synopsis (300 characters), the banner, the trailer and the main studio of each show | A preview or a featured show then needs no request of its own. The whole text comes with the show page, as before | 07, 08 |
| G89 | Answers that are not about one show are kept in a table of their own, by question, and hold only the IDs of their shows. What the shows are stays in `shows` | A setting is loaded into memory at every start and was a place for two lists only. With the IDs alone, a show is never older in one row than in another | 07, 08 |
| G90 | The rows of Home have names, and one command answers any number of them. Those about this computer ask nobody | One command can put the rows AniList is asked for into as few requests as there can be, and a new row needs no new command | 03, 08 |
| G91 | A filter by studio is applied in the host, to the pages of the studio's shows | AniList's list of shows takes no studio. A page may hold fewer shows than others | 08 |
| G92 | The key that opens the preview of a card is `I`. The Menu key and Shift+F10 keep opening the card's menu, which offers everything the preview does | Space and Enter open the card, and the Menu key is expected to open a menu. A letter is free, since a card takes no text | DESIGN.md, 14 |
| G93 | Home asks for all its rows when it opens, in two groups, and for nothing by scrolling. A row that is far from the window is not drawn yet, and skeletons hold its height | Only the answer says whether a row has anything, and one that is empty is not there at all. Two calls to the host answer every row, while a request for each row that comes near would make scrolling wait. Drawing is what costs memory and time | 02, 08, 15 |
| G94 | Browse, Discover and the results of a search are one screen, and all that is chosen there is in its address. The search lies over any screen and asks AniList once the keys rest, with a later search in place of an earlier one | Three screens had each a part of the filters, and lost them on the way to a show and back. AniList allows few requests in a minute, so a letter is not worth one | 02, 08 |
| G95 | The queue and the sleep timer belong to the session in the host, and are not stored. The tracks, subtitle delay and speed a user picks are kept for each show, tracks by language and title | Only the host knows when a file has ended, also while the page sleeps or another screen is open. A queue from days ago would surprise. The number of a track differs between two files of one show, its language seldom does | 05, 07 |
| G96 | What happened is stored as a kind and its parameters, once for each subject, and listed behind the bell whatever the settings say. Only notifications of the desktop are opt-in. What can be settled, such as a conflict, leaves the list once it is. Statistics are sums over the local history, made when the page is opened | A list that is only looked at disturbs nobody. Stored words would stay in the language of that day. A note about a trouble that is over is a second trouble | 02, 07, 08 |
| G97 | One service syncs with the trackers, one thing at a time for each. A change here is queued in the database and sent after 10 s, a failed one again by a fixed schedule. AniList's requests for lists and for the account go through one limiter. A sync by itself reads only what changed, and the whole list once a day. A progress that fell on a tracker falls here | A change must not wait for the next sync, nor be lost by a restart or a bad connection. AniList counts all requests of an address together. Correcting a mistake on the tracker has to work as well as here, and the history shows what was watched | 03, 07, 08 |
| G98 | A sign-in ends in the browser: AniList's by a link `moonreel://`, MyAnimeList's at a page this computer serves on a fixed port, with the link as its way out. The host finishes it without the page, and pasting stays possible. The scheme is registered without the deep-link plugin. Nothing is synced before the user has seen the comparison of both lists | A page on this computer needs nothing from the desktop, so it works in every package, but AniList's answer is in a fragment, which a browser does not send. The plugin would do again what the single-instance plugin does. A first sync writes into two lists that were kept apart for years | 02, 07, 08, 11 |
| G99 | A sync compares an entry field by field, with what the tracker held when both agreed. Notes are synced only when the user turns that on. AniList's custom lists are the collections of My List, by name | Two programs that change different fields of one show are no conflict, and only a comparison with the last agreed value tells which side changed. Notes were promised to stay on this computer. AniList knows its lists only by name, so there is no renaming: that would be a deletion there | 02, 07, 08 |
| G100 | What an AniList account holds beside its list is read when it is looked at, at most once an hour, and never polled; what others do is not kept at all. Moonreel sends three mutations for it: a favourite, a vote on a recommendation and a like of an activity. Without an account none of its controls is there | AniList's token has no scopes, so the user has to be able to trust that nothing else is done with it. A control that is there and does nothing without an account would advertise the account. "Recommended for you" could be asked for without one, but it needs scores, and it keeps the interface without an account as it was | 02, 08 |
| G101 | The app and the page's process are held back in how freely they take memory: two pools of glibc's allocator with a fixed limit from which a block goes back to the system, and a garbage collector that works as on a computer with 512 MB (`JSC_forceRAMSize`). The in-window player is given up after 10 minutes without a session | The collector goes by the memory of the computer, and on one with 48 GB let hundreds of megabytes of dead objects pile up while a list was scrolled. The variable is internal to WebKit, which has no function for it; a version without it only takes more. 256 MB saved some 40 MB more and cost frames in the grid. Tried and left out: `CacheModel::DocumentViewer`, which changed nothing beyond the spread of the runs, and dropping old answers in the page, which are 5 MB in a library of 2,000 | 05, 15, 19 |

## Retired design decisions

None of these holds any more. They keep their numbers, because other documents and comments
name them.

| # | What it said | What ended it, and what holds now |
|---|---|---|
| G1 | ani-cli was used for three things only: search, episode lists, resolving stream links | G73. Files come from the folders of the user (D8) |
| G2 | Moonreel ran yt-dlp and ffmpeg itself, for a download queue with pause and progress | G73. Nothing is downloaded (D10) |
| G7 | ani-cli's own history file was offered for import, and written back to only on request | G73 |
| G8 | Subtitles and dub in English only, since ani-cli offered no more | G73. The languages of sound and subtitles are settings |
| G10 | The shell to use on Windows | D4, on 2026-12-27 |
| G11 | Tools came from the system first, and else as downloads pinned by checksum. mpv was never downloaded | G73. mpv still comes from the system, a Flatpak or the AppImage (G21) |
| G12 | The upstream script was fetched by commit and checksum, and not stored in the repository | G73 |
| G13 | No scheduled job on public CI ran the engine against the source site | G73 |
| G16 | A tray icon existed only while downloads went on without the window | G73. What a closed window does while a player runs is G34 |
| G25 | The engine manifest was signed on the maintainer's machine only, with a current and a spare key | G73 |
| G27 | Tools that Moonreel installed came from their own release pages | G73 |
| G28 | The source site was not named in the interface or in public text | G73 |
| G29 | The provider's recorded pages were kept out of the public repository | G73 |
| G31 | An engine pack declared what sub or dub changed | G73 |
| G32 | "Exact match only" was a filter of Moonreel, not a mode of the script | G73 |
| G35 | A show without a match was identified by one engine call before it was downloaded, listed or marked | G73, found on 2026-12-29. The engine call is gone. A file without a match is played directly, and is matched by hand before its show is listed or marked |
| G38 | Downloads used 8 connections for each job | G73 |
| G40 | The source was never asked on a timer | G73. Airing times still come from AniList (G4) |
| G58 | A download that needed ffmpeg was refused behind a proxy that ffmpeg ignores | G73 |
| G59 | A finished download was checked before it was placed, and replaced nothing of the user | G73. Library folders are never written to (G70) |
| G60 | The engine manifest was one file, signature and list together | G73 |
| G61 | A new engine pack was tested at the source only behind something the user did | G73 |
| G62 | A list signed with the spare key retired the current one | G73 |
| G63 | A build had both manifest keys or none | G73 |
| G64 | A banner with a warning of the project went before the engine's health banner | G73 |
| G65 | A pinned tool version was at least 14 days old, except for a security fix | G73 |
