# Design documents

This page is for those who work on Moonreel. The documents describe the app as it is. What
is decided and still to come is in the [roadmap](16-roadmap.md), and marked `planned` in the
[feature list](01-product-scope.md#feature-list).

Not all of them are there yet: parts of 2 to 15, 18, 19 and appendix B still describe the
streaming engine and the downloads that were removed on 2026-12-28. Stage A of the roadmap
brings them up to date. Until then [17](17-decisions.md) wins.

## The idea in one paragraph

Moonreel is a local-first desktop anime library and player. Users bring their own anime
files (single seasons, multi-cour splits, multi-season packs, standalone movies, OVAs and
extras). Moonreel scans their folders read-only, parses the names of folders and files,
matches them to AniList for metadata and artwork, and shows what is on disk wherever a show
appears. It plays them in its own window, or in `mpv`, VLC, Syncplay or a custom player,
with resume, AniSkip and the next episode by itself where the player can be controlled. An
AniList or MyAnimeList account can be connected to keep the list there in step. Its
interface is being given a cinema layout: a billboard, rows and a title page.

## Decisions at a glance

|                |                                                                                                                |
| -------------- | -------------------------------------------------------------------------------------------------------------- |
| Audience       | Anime viewers with local video collections. No accounts, no telemetry                                          |
| Platforms      | Linux on x86-64, on any distribution, and the Steam Deck                                                       |
| Stack          | Tauri 2, React 19, TypeScript, Rust                                                                            |
| Media source   | Local user folders, scanned strictly read-only (`crates/library`). No scrapers, no downloader                  |
| Metadata       | AniList public GraphQL API (covers, banners, relations, schedules, `idMal` for AniSkip); Kitsu for episode titles |
| Player         | `libmpv` in the window first; external `mpv` (IPC control), VLC, Syncplay or a custom command                  |
| Tracking       | Local history, resume and watchlist; optional sync with AniList and MyAnimeList                                |
| Look           | "Moonlit" palette (night-blue surfaces, moon-gold accent) in a cinema layout ([`DESIGN.md`](../DESIGN.md))     |
| Distribution   | GitHub Releases and the AUR, unsigned builds                                                                   |
| Licence        | GPL-3.0-or-later                                                                                               |

Every decision, its alternatives and its reason: [17-decisions.md](17-decisions.md).

## Documents

Read in this order to build the app.

| #   | Document                                                                   | Answers                                                                     |
| --- | -------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| 1   | [Product scope](01-product-scope.md)                                       | What it is, goals, non-goals, the numbered feature list                     |
| 2   | [Screens and flows](02-screens-and-flows.md)                               | Every screen, subsites, states, and main user flows                         |
| 3   | [Architecture](03-architecture.md)                                         | Modules, core types, process model, the IPC contract, security model        |
| 4   | [Local library](04-local-library.md)                                       | Folder scanner, anime filename/folder parser, AniList matching, relinking   |
| 5   | [Player](05-player.md)                                                     | Back ends, session rules, mpv IPC control, AniSkip, in-window player        |
| 7   | [Data and storage](07-data-and-storage.md)                                 | Paths, SQLite schema, caches, import and export                             |
| 8   | [Metadata and trackers](08-metadata-and-trackers.md)                       | AniList, Kitsu, AniSkip, tracker sync                                       |
| 9   | [Settings](09-settings.md)                                                 | Every setting, default and range                                            |
| 10  | [Errors and recovery](10-errors-and-recovery.md)                           | Error catalogue, automatic recovery, logs, diagnostics                      |
| 11  | [Platforms and packaging](11-platforms-and-packaging.md)                   | Support matrix, player discovery, packages, build                           |
| 12  | [Updates](12-updates.md)                                                   | App updater, keys, release procedures                                       |
| 13  | [Legal and distribution](13-legal-and-distribution.md)                     | Licences, network endpoints, privacy                                        |
| 14  | [Translations, input and accessibility](14-i18n-and-accessibility.md)      | String files, spatial navigation, controller mapping, shortcuts, WCAG       |
| 15  | [Test strategy](15-testing.md)                                             | Fixtures, fakes, what CI runs, release checklist                            |
| 16  | [Roadmap](16-roadmap.md)                                                   | The stages still to come, and what ends each                                |
| 17  | [Decisions](17-decisions.md)                                               | The record every other document follows                                     |
| 18  | [Design foundation and workflow](18-design-workflow.md)                    | How `DESIGN.md` becomes code, which design skills to use when               |
| 19  | [Stack](19-stack.md)                                                       | Every package and version, typed IPC, checks, the supply chain, skills      |
| B   | [Open spikes](appendix-b-open-spikes.md)                                   | Remaining technical spikes (in-window player, trackers, Steam Deck)         |

Also: [`DESIGN.md`](../DESIGN.md) (the design system), [`AGENTS.md`](../AGENTS.md) (rules
for agents working in this repository), [`skills/`](../skills/) (project skills) and
`skills-lock.json` (pinned external skills).
