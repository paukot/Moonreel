# Moonreel

A desktop client for [ani-cli](https://github.com/pystardust/ani-cli): search, watch, keep
a watchlist and download, without a terminal.

> **Early.** There are no releases and no packages yet. To use it you build it yourself. It
> has been built and run on Linux only, and as a whole it has been tried with a made-up
> source only.

## What it does

- Searches and lists episodes through an unchanged copy of ani-cli.
- Plays in mpv, VLC, Syncplay or a command of your own. With mpv it remembers where you
  stopped and goes on with the next episode.
- Shows posters and show pages from AniList, and keeps a watchlist and a history.
- Downloads episodes and plays them without a connection.
- Takes over the history of ani-cli.
- Keeps what it records on your computer. No account, no analytics, no crash reports.

Not there yet: a player inside the window, and sync with tracking services.

## What you need

- Linux with WebKitGTK 4.1.
- curl.
- mpv 0.35 or newer. VLC and other players work too, with fewer controls.
- For downloads: yt-dlp from 2024 or newer, and ffmpeg 5 or newer.

Install these with your system's package manager. Moonreel cannot install them for you yet.

## Install

Building needs [Rust through rustup](https://rustup.rs), which picks the version this
repository asks for, Node 26, and the packages listed under
[Build](docs/11-platforms-and-packaging.md#build). Then:

```sh
npm ci
npm run engine:fetch
npm run tauri build -- --no-bundle
```

`engine:fetch` downloads the ani-cli script from its own repository and checks that it is
the expected file. The program is then `target/release/moonreel`. Keep it where it
was built: it reads files that lie beside it.

## The first start

1. Choose a language and confirm that you have read what the app is.
2. See which of the programs it needs were found.
3. Wait for the self-test to pass.
4. If you used ani-cli, take over its history.

## Your data

| System  | Data folder                                       |
| ------- | ------------------------------------------------- |
| Linux   | `~/.local/share/dev.moonreel.app/`                |
| Windows | `%APPDATA%\dev.moonreel.app\`                     |
| macOS   | `~/Library/Application Support/dev.moonreel.app/` |

Moonreel also keeps a cache in your system's cache folder. Downloads go to a `Moonreel`
folder in your videos folder, or where you choose.

Deleting the program leaves your data. To remove the data too, first use Settings →
Advanced → Delete all data. Downloaded files stay.

[What goes over the network](docs/13-legal-and-distribution.md#privacy)

## Official channels

Only this repository and, once there are any, its releases. A package from anywhere else is
not from the project.

## Accessibility

Screen reader support depends on the web view of your system; on Linux (WebKitGTK with
Orca) it is the weakest. External players have their own accessibility. Right-to-left
languages are not supported.

## Disclaimer

Moonreel is a graphical front end for ani-cli. It does not host, store or distribute any
video. Streams are found by ani-cli on third-party sites that Moonreel's authors do not
control and are not affiliated with. Whether using such sites is lawful depends on where
you live; you are responsible for how you use this software. Moonreel is not affiliated
with ani-cli, AniList, MyAnimeList, Kitsu or any studio or streaming service. It is free
software under the GPL-3.0-or-later, provided without warranty.

## Reporting a problem

In the app: Settings → About → Report a problem. Attach the diagnostics file (Settings →
Advanced → Export diagnostics) and look through it first. No links to streams or streaming
sites, and no requests for sources. The rules for the project's pages are in
[the legal and distribution document](docs/13-legal-and-distribution.md#the-projects-public-face).

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE).

---

The rest of this page is for those who work on Moonreel. It describes what Moonreel is
meant to be, not only what works today. The documents were written on 2026-12-25 against
ani-cli 5.2.4; the experiments that must confirm them, and the results so far, are in
[appendix B](docs/appendix-b-open-spikes.md).

## The idea in one paragraph

ani-cli finds streams; Moonreel is everything around that. It runs an untouched copy of
the ani-cli script through a small bridge file of its own to search, list episodes and
resolve stream links. Posters, show pages, the watchlist, history, resume, intro
skipping, the download queue, tracker sync and the player controls are Moonreel's own.
When ani-cli changes its source, Moonreel receives a signed "engine pack" (a script
version plus its matching bridge) without needing an app release.

## Decisions at a glance

|                     |                                                                                                              |
| ------------------- | ------------------------------------------------------------------------------------------------------------ |
| Audience            | People who would not use a terminal. No accounts, no telemetry                                               |
| Platforms           | Linux, Windows, macOS, Steam Deck. BSD from source                                                           |
| Stack               | Tauri 2, React, TypeScript, Rust                                                                             |
| ani-cli integration | A bridge that calls the script's own functions, with a slower outside-in fallback                            |
| Player              | In-window (libmpv), plus external mpv, IINA, VLC, Syncplay or a custom command                               |
| Tracking            | Local history always; optional sync with AniList, MyAnimeList, Kitsu                                         |
| Downloads           | Full queue with pause, resume, batches, naming templates, offline playback                                   |
| Updates             | App: signed, on a click. Engine: signed packs, automatic. Unsigned newest script: only by an explicit button |
| Look                | "Moonlit": night-blue surfaces, one moon-gold accent ([`DESIGN.md`](DESIGN.md))                              |
| Distribution        | GitHub Releases and the AUR, unsigned builds                                                                 |
| Licence             | GPL-3.0-or-later                                                                                             |

Every decision, its alternatives and its reason: [docs/17-decisions.md](docs/17-decisions.md).

## Documents

Read in this order to build the app.

| #   | Document                                                                   | Answers                                                                      |
| --- | -------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| 1   | [Product scope](docs/01-product-scope.md)                                  | What it is, goals, non-goals, the numbered feature list, parity with ani-cli |
| 2   | [Screens and flows](docs/02-screens-and-flows.md)                          | Every screen with a text sketch, every state, the main flows                 |
| 3   | [Architecture](docs/03-architecture.md)                                    | Modules, core types, process model, the IPC contract, security model         |
| 4   | [Engine: integrating ani-cli](docs/04-engine-ani-cli.md)                   | The contract with ani-cli, both modes, the bridge, failure handling          |
| 5   | [Player](docs/05-player.md)                                                | Back ends, the session rules, mpv control, the in-window player per OS       |
| 6   | [Downloads](docs/06-downloads.md)                                          | Jobs, queue, tools, naming, the offline library                              |
| 7   | [Data and storage](docs/07-data-and-storage.md)                            | Paths, the database schema, secrets, caches, import and export               |
| 8   | [Metadata and trackers](docs/08-metadata-and-trackers.md)                  | AniList, AniSkip, title matching, the three trackers, sync rules             |
| 9   | [Settings](docs/09-settings.md)                                            | Every setting, default and range                                             |
| 10  | [Errors and recovery](docs/10-errors-and-recovery.md)                      | The error catalogue, automatic recovery, logs, diagnostics                   |
| 11  | [Platforms and packaging](docs/11-platforms-and-packaging.md)              | Support matrix, tools, packages per OS, build                                |
| 12  | [Updates](docs/12-updates.md)                                              | App updater, engine manifest, the escape hatch, keys, release procedures     |
| 13  | [Legal and distribution](docs/13-legal-and-distribution.md)                | Risks, licences, network endpoints, privacy, questions for a lawyer          |
| 14  | [Translations, input and accessibility](docs/14-i18n-and-accessibility.md) | String files, spatial navigation, controller mapping, shortcuts, WCAG        |
| 15  | [Test strategy](docs/15-testing.md)                                        | Fixtures, fakes, what CI runs, the release checklist                         |
| 16  | [Roadmap](docs/16-roadmap.md)                                              | Ten phases with exit criteria and cut lines                                  |
| 17  | [Decisions](docs/17-decisions.md)                                          | The record every other document follows                                      |
| 18  | [Design foundation and workflow](docs/18-design-workflow.md)               | How `DESIGN.md` becomes code, which design skills to use when                |
| 19  | [Stack](docs/19-stack.md)                                                  | Every package and version, typed IPC, checks, the supply chain, agent skills |
| A   | [ani-cli reference](docs/appendix-a-ani-cli-reference.md)                  | Verified facts about ani-cli 5.2.4                                           |
| B   | [Open spikes](docs/appendix-b-open-spikes.md)                              | Everything that still has to be proven by experiment                         |

Also: [`DESIGN.md`](DESIGN.md) (the design system), [`AGENTS.md`](AGENTS.md) (rules for
agents working in this repository), [`skills/`](skills/) (seven project skills for coding
agents) and `skills-lock.json` (seven more from outside, pinned by commit and hash).
After cloning, `node scripts/skills.mjs install` makes both sets available to an agent.

## How much of this is verified

| Verified by reading the source or official documentation on 2026-12-25                                                                                              | Not verified                                                                                         |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| ani-cli 5.2.4's behaviour, flags, hooks and messages; the bridge and fallback mode on Linux, against a made-up site and in one live run with one show (S1, S2, S22) | That both modes work on macOS and Windows, and with other shows than the one tried                   |
| Tauri 2 updater, deep links, packaging options                                                                                                                      | The in-window player on Linux and macOS (S8, S10)                                                    |
| AniList terms, rate limit and sign-in; MyAnimeList sign-in and API agreement; AniSkip endpoints                                                                     | Everything about Kitsu's API (S12); MyAnimeList list endpoints (S11)                                 |
| Tailwind v4 theme variables; the DESIGN.md format, and that its linter accepts the file (S17); mpv's control socket on Linux (S4)                                   |                                                                                                      |
| WCAG contrast ratios of the palette (computed)                                                                                                                      | Third-party download pages and exact file names for managed tools                                    |
| Version, licence and upkeep of every package in [19](docs/19-stack.md), on the npm and crates.io registries                                                         | That packages not yet in use build and work together: only those in use have been compiled, on Linux |
| Every pinned skill, read in full at its pinned commit                                                                                                               |                                                                                                      |

The bundle identifier `dev.moonreel.app` is a placeholder to settle before the first
release. Read [13](docs/13-legal-and-distribution.md) before publishing anything.
