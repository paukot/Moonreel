---
name: rust-host-work
description: Rules for Rust in Moonreel's crates/ and src-tauri/ when the change is not an IPC change. Covers crate borders, error enums, async work, running other programs, HTTP, workspace lints, logging and Rust tests. Use when editing a .rs file under crates/ or src-tauri/, a Rust test in a tests/ folder, or the workspace lint table, and whenever code starts another program, makes an HTTP request, writes a log line, does blocking work or needs unsafe.
license: GPL-3.0-or-later
---

# Rust host work

Rules for Rust in `crates/` and `src-tauri/` when a change does not touch the IPC
contract. Each rule names the document or decision behind it.

## Read first

| For | Read |
|---|---|
| Where a file goes; crates and their jobs | [03, Repository layout](../../../docs/03-architecture.md#repository-layout), [Modules](../../../docs/03-architecture.md#modules), [Core types](../../../docs/03-architecture.md#core-types-cratescommon) |
| Runtime, threads, subprocesses, untrusted input, secrets | [03, Process and threading model](../../../docs/03-architecture.md#process-and-threading-model), [Security model](../../../docs/03-architecture.md#security-model) |
| Crate versions and features, lints, toolchain, the rule on looking APIs up | [19, Rust](../../../docs/19-stack.md#rust), [Toolchain](../../../docs/19-stack.md#toolchain), [How to read the tables](../../../docs/19-stack.md#how-to-read-the-tables) |
| Engine environment and limits; player and download commands | [04, Runtime and environment](../../../docs/04-engine-ani-cli.md#runtime-and-environment), [05](../../../docs/05-player.md), [06](../../../docs/06-downloads.md) |
| Error codes, retries, crashes, logs; hosts and privacy; seams and fakes | [10](../../../docs/10-errors-and-recovery.md), [13, Privacy](../../../docs/13-legal-and-distribution.md#privacy), [15](../../../docs/15-testing.md) |
| Rules for every task; decisions (D and G numbers); open spikes | [AGENTS.md](../../../AGENTS.md), [17](../../../docs/17-decisions.md), [appendix B](../../../docs/appendix-b-open-spikes.md) |

## Crate borders

- `src-tauri` (crate `moonreel-desktop`) is glue only. No business rules live there
  ([03, Modules](../../../docs/03-architecture.md#modules), also for the next rule).
- `engine` depends on `tools` and `storage`, `downloads` on `engine`, `tools` and `storage`, `tools` on `updates` and `storage`,
  `updates` on `storage`. `engine` and `updates` never name each other: a pack's
  self-test runs through a trait the host wires to `engine`. Only `engine` starts a shell.
- `crates/common` holds the IDs, the error type, time and paths (03, Repository layout).
- A module's tables are reached only through its API (03, "One picture", rule 4).
- 03 names no other edges. Write a new one into 03 in the same change
  ([AGENTS.md](../../../AGENTS.md#when-documents-and-reality-disagree)).

## Errors

- Each crate returns its own `thiserror` enum. Commands return `Result<T, CommandError>`;
  its fields are in [03, IPC contract](../../../docs/03-architecture.md#ipc-contract).
- Take `code` from the [Catalogue](../../../docs/10-errors-and-recovery.md#catalogue) in
  10, which is also the source of the rules below. Never rename a code: add a new one,
  with its row there and its strings (hand the strings to `i18n-strings`).
- Rust returns codes, not words. `detail` is English, for logs and diagnostics (10).
- A panic is caught at the task boundary and fails the command with `app.internal`. A
  subprocess crash fails its operation, with the exit status in `detail` (Crashes).
- Retry only where Automatic recovery lists it. Never retry blindly against the source.

## Async

- The runtime is Tokio, started by Tauri. Module APIs are `async`. This rule and those
  below come from [03](../../../docs/03-architecture.md#process-and-threading-model).
- Never block a runtime thread: blocking work (file hashing, archive extraction) goes
  through `spawn_blocking`. SQLite is reached through `sqlx`, which is async (D15).
- libmpv's event loop is drained on a dedicated thread that forwards into a Tokio channel.
- Cancel with `tokio-util` cancellation tokens (19, Rust). A newer search cancels an
  older one still running ([04](../../../docs/04-engine-ani-cli.md#timeouts-and-limits)).
- The window is interactive before any network call returns (start-up order).

## Running other programs

1. Build an argument vector, never a shell string. The only shell is `sh <bridge> <args…>`
   or `sh <ani-cli> <args…>` with fixed script paths; titles and queries are separate
   arguments ([03, Security model](../../../docs/03-architecture.md#security-model)).
2. Clear the environment and build it explicitly (03). Engine children get exactly the
   variables in [04, Environment](../../../docs/04-engine-ani-cli.md#environment), the
   scratch folder as working directory and a closed standard input. Players get
   `users_env` of `crates/tools` (03), and download tools those listed in 03.
3. Start it through the app's one `Processes` of `crates/tools`, which ends everything at
   exit. It spawns with `process-wrap` ([19, Rust](../../../docs/19-stack.md#rust)): own process
   group (Unix) or job object (Windows), piped stdio, no console window on Windows. A
   timeout or app exit kills the whole tree. Enforce the limit below.

| What | Limit | Then | Source |
|---|---|---|---|
| Engine `search`, `episodes`, `resolve` | 20, 20, 45 s in bridge mode; 30, 40, 75 s in fallback mode | Kill the group; `engine.timeout` | [04](../../../docs/04-engine-ani-cli.md#timeouts-and-limits) |
| Engine calls at once | 1 `search`, 2 `episodes`, 2 `resolve`; 1 s between process starts | | same |
| Engine `selftest`; engine output | 5 s; 2 MB | As the first row; over 2 MB aborts with `engine.parse_failed` | same |
| `<tool> --version` | 5 s | | [11](../../../docs/11-platforms-and-packaging.md#discovery) |
| mpv control socket appears | 5 s | `player.backend_start_failed`; Flatpak mpv becomes launch-only | [05, Starting](../../../docs/05-player.md#starting), [Errors](../../../docs/05-player.md#errors) |
| Download with no progress; subtitle fetch | 120 s; 20 s | Kill, `downloads.stalled`; the job completes without subtitles | [06, Errors](../../../docs/06-downloads.md#errors), [6. Finish](../../../docs/06-downloads.md#6-finish) |
| Stopping a download tool | SIGINT to the group, SIGTERM after 1 s, SIGKILL after 5 s in all (Unix); terminate the job object (Windows) | | [06](../../../docs/06-downloads.md#5-pause-resume-cancel-retry) |
| VLC, Syncplay, custom command | None: started detached, outside the group Moonreel kills on exit | | [05](../../../docs/05-player.md#launch-only-back-ends-vlc-syncplay-custom) |

Unproven until its spike in [appendix B](../../../docs/appendix-b-open-spikes.md) has run:
the mpv socket on Windows and macOS (S4; Linux is done), IINA (S5; Flatpak mpv is done), yt-dlp
resume on Windows and macOS (S6; Linux is done).

## HTTP

- Moonreel's HTTP client never requests the source site. Only ani-cli, the player and the
  download tools reach it ([03, rule 2](../../../docs/03-architecture.md#one-picture)).
- One stack: `reqwest` with default features off and the features in
  [19, Rust](../../../docs/19-stack.md#rust), so TLS is `rustls` only.
- Every request goes through Moonreel's HTTP client, which refuses any host outside the
  "Network endpoints" table of 13. A clippy lint bans the HTTP library outside
  `crates/common` ([15](../../../docs/15-testing.md#network-allow-list)).
- A new host needs a row in that table. Send the user agent `Moonreel/<version>`. No
  telemetry, analytics or crash reports (13, "Privacy").
- `network.proxy` serves Moonreel's own requests and goes to the engine and download
  tools as `all_proxy`. Empty means the environment's proxy variables
  ([09](../../../docs/09-settings.md#advanced)).

## Lints, toolchain and library APIs

- `[workspace.lints]` denies `unsafe_code`. It is allowed back, with a comment saying why,
  only in `crates/player/src/embedded/` and the per-OS window glue.
- Clippy denies `unwrap_used`, `expect_used`, `panic`, `dbg_macro` and `print_stdout`
  outside tests (both rules: [19, Rust](../../../docs/19-stack.md#rust)).
- Rust is pinned in `rust-toolchain.toml`. It is bumped by hand in its own commit, never
  as a side effect ([19, Toolchain](../../../docs/19-stack.md#toolchain)).
- Look each crate API up in the live documentation tool (Context7) at the lock file's
  version. Only what the lock file holds has been compiled (19, "How to read the tables").

## Logging

- Use `tracing`: one file per day, the newest seven kept (G46), levels error, warn, info
  (default) and debug ([03, Logging](../../../docs/03-architecture.md#logging)).
- Log every subprocess start with its argument vector. Below debug level, queries and
  titles in it become `<query>` and `<title>`.
- Never log tokens, the Kitsu password, a full stream URL (only scheme, host and first
  path segment), a search query at `info`, or a file path outside Moonreel's own folders
  (home becomes `~`) ([10, Logs](../../../docs/10-errors-and-recovery.md#logs)).
- Secrets stay out of the database, logs, events and diagnostics (03, "Security model").

## Tests

- Tests go in the crate's `tests/` folder or a `_test.rs` companion, never an inline
  module ([15](../../../docs/15-testing.md)). Cross-crate tests: `src-tauri/tests/` (03).
- Everything that talks to the outside sits behind a seam a test can replace. Use the
  fakes 15 describes: a fake runner and the fake scripts in `engine/fixtures/`, a fake
  mpv binary, fake `yt-dlp` and `ffmpeg` binaries, a local mock server (`wiremock`), a
  mock keychain store, a paused Tokio clock.
- Tests run offline: never touch the source site, AniList, a tracker or AniSkip (G13).
- A rule written as a table in the documents is tested as a table, error mapping included.

## Other skills

| Change | Skill |
|---|---|
| A command, a host event, a persisted setting or a database migration | `tauri-ipc-feature` |
| Adding, upgrading or removing a crate, a Tauri plugin or the toolchain pin | `dependency-change` |
| Shell files in `engine/`, engine packs, the manifest, fixtures, mapping upstream messages | `engine-pack-change` |
| A user-visible string, including the strings of a new error code | `i18n-strings` |
| General Rust style | `rust-best-practices`, pinned from outside ([D18](../../../docs/17-decisions.md#d18-agent-skills-the-projects-own-plus-pinned-ones-from-outside-settled)). Ignore its inline test modules and its front matter's request to run `cargo` and `rustc` without a prompt, do not rely on its `Send` and `Sync` table, and take API facts from live documentation. This skill wins where the two disagree (G49) |

## Checks

Run each once at the end ([19](../../../docs/19-stack.md#checks-before-a-change-is-done)).

1. `cargo fmt --all`
2. `cargo clippy --workspace --all-targets --all-features -- -D warnings`
3. The affected tests. Whole workspace: `cargo nextest run --workspace --all-features`
4. If a type that crosses IPC changed: `npm run gen:types` and `npm run gen:commands`
