# Design documents

This page is for those who work on Moonreel. It describes what Moonreel is
meant to be, not only what works today. The documents were written on 2026-12-25 against
ani-cli 5.2.4; the experiments that must confirm them, and the results so far, are in
[appendix B](appendix-b-open-spikes.md).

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
| Look                | "Moonlit": night-blue surfaces, one moon-gold accent ([`DESIGN.md`](../DESIGN.md))                              |
| Distribution        | GitHub Releases and the AUR, unsigned builds                                                                 |
| Licence             | GPL-3.0-or-later                                                                                             |

Every decision, its alternatives and its reason: [17-decisions.md](17-decisions.md).

## Documents

Read in this order to build the app.

| #   | Document                                                                   | Answers                                                                      |
| --- | -------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| 1   | [Product scope](01-product-scope.md)                                  | What it is, goals, non-goals, the numbered feature list, parity with ani-cli |
| 2   | [Screens and flows](02-screens-and-flows.md)                          | Every screen with a text sketch, every state, the main flows                 |
| 3   | [Architecture](03-architecture.md)                                    | Modules, core types, process model, the IPC contract, security model         |
| 4   | [Engine: integrating ani-cli](04-engine-ani-cli.md)                   | The contract with ani-cli, both modes, the bridge, failure handling          |
| 5   | [Player](05-player.md)                                                | Back ends, the session rules, mpv control, the in-window player per OS       |
| 6   | [Downloads](06-downloads.md)                                          | Jobs, queue, tools, naming, the offline library                              |
| 7   | [Data and storage](07-data-and-storage.md)                            | Paths, the database schema, secrets, caches, import and export               |
| 8   | [Metadata and trackers](08-metadata-and-trackers.md)                  | AniList, AniSkip, title matching, the three trackers, sync rules             |
| 9   | [Settings](09-settings.md)                                            | Every setting, default and range                                             |
| 10  | [Errors and recovery](10-errors-and-recovery.md)                      | The error catalogue, automatic recovery, logs, diagnostics                   |
| 11  | [Platforms and packaging](11-platforms-and-packaging.md)              | Support matrix, tools, packages per OS, build                                |
| 12  | [Updates](12-updates.md)                                              | App updater, engine manifest, the escape hatch, keys, release procedures     |
| 13  | [Legal and distribution](13-legal-and-distribution.md)                | Risks, licences, network endpoints, privacy, questions for a lawyer          |
| 14  | [Translations, input and accessibility](14-i18n-and-accessibility.md) | String files, spatial navigation, controller mapping, shortcuts, WCAG        |
| 15  | [Test strategy](15-testing.md)                                        | Fixtures, fakes, what CI runs, the release checklist                         |
| 16  | [Roadmap](16-roadmap.md)                                              | Ten phases with exit criteria and cut lines                                  |
| 17  | [Decisions](17-decisions.md)                                          | The record every other document follows                                      |
| 18  | [Design foundation and workflow](18-design-workflow.md)               | How `DESIGN.md` becomes code, which design skills to use when                |
| 19  | [Stack](19-stack.md)                                                  | Every package and version, typed IPC, checks, the supply chain, agent skills |
| A   | [ani-cli reference](appendix-a-ani-cli-reference.md)                  | Verified facts about ani-cli 5.2.4                                           |
| B   | [Open spikes](appendix-b-open-spikes.md)                              | Everything that still has to be proven by experiment                         |

Also: [`DESIGN.md`](../DESIGN.md) (the design system), [`AGENTS.md`](../AGENTS.md) (rules for
agents working in this repository), [`skills/`](../skills/) (seven project skills for coding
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
| Version, licence and upkeep of every package in [19](19-stack.md), on the npm and crates.io registries                                                         | That packages not yet in use build and work together: only those in use have been compiled, on Linux |
| Every pinned skill, read in full at its pinned commit                                                                                                               |                                                                                                      |

Read [13](13-legal-and-distribution.md) before publishing anything.
