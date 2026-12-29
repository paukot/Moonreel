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
| Player back ends and what they are started with; scanning and matching local files | [05](../../../docs/05-player.md), [04](../../../docs/04-local-library.md) |
| Error codes, retries, crashes, logs; hosts and privacy; seams and fakes | [10](../../../docs/10-errors-and-recovery.md), [13, Privacy](../../../docs/13-legal-and-distribution.md#privacy), [15](../../../docs/15-testing.md) |
| Rules for every task; decisions (D and G numbers); open spikes | [AGENTS.md](../../../AGENTS.md), [17](../../../docs/17-decisions.md), [appendix B](../../../docs/appendix-b-open-spikes.md) |

## Crate borders

- `src-tauri` (crate `moonreel-desktop`) is glue only. No business rules live there
  ([03, Modules](../../../docs/03-architecture.md#modules)).
- `catalog`, `library`, `trackers` and `updates` depend on `common` and `storage`, `player`
  on those two and on `tools`, `storage` and `tools` on `common` alone. No crate in
  `crates/` depends on `tauri` (G51), and none starts a shell.
- `crates/common` holds the IDs, the error type, time and paths (03, Repository layout).
- A module's tables are reached only through its API (03, "One picture", rule 4).
- A new edge between crates goes into 03 in the same change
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
- Retry only where Automatic recovery lists it.

## Async

- The runtime is Tokio, started by Tauri. Module APIs are `async`. This rule and those
  below come from [03](../../../docs/03-architecture.md#process-and-threading-model).
- Never block a runtime thread: blocking work (walking a folder, writing a file) goes
  through `spawn_blocking`. SQLite is reached through `sqlx`, which is async (D15).
- libmpv's event loop is drained on a dedicated thread that forwards into a Tokio channel.
- Cancel with `tokio-util` cancellation tokens (19, Rust).
- The window is interactive before any network call returns (start-up order).

## Running other programs

1. Build an argument vector, never a shell string: Moonreel starts no shell. A title or a
   file path is one argument of its own, the custom player command included.
2. Clear the environment and build it explicitly. Players get `users_env` of `crates/tools`.
3. Start it through the app's one `Processes` of `crates/tools`, which ends everything at
   exit. It spawns with `process-wrap` ([19, Rust](../../../docs/19-stack.md#rust)): own process
   group, piped stdio. A timeout or app exit kills the whole tree. Enforce the limit below.

| What | Limit | Then | Source |
|---|---|---|---|
| `<tool> --version` | 5 s | | [11](../../../docs/11-platforms-and-packaging.md#discovery) |
| mpv control socket appears | 5 s | `player.backend_start_failed`; Flatpak mpv becomes launch-only | [05, Starting](../../../docs/05-player.md#starting), [Errors](../../../docs/05-player.md#errors) |
| Stopping a followed program | SIGINT to the group, SIGTERM after 1 s, SIGKILL after 5 s in all | | `crates/tools/src/process.rs` |
| VLC, Syncplay, custom command | None: started detached, outside the group Moonreel kills on exit | | [05](../../../docs/05-player.md#launch-only-back-ends-vlc-syncplay-custom) |

## HTTP

- One stack: `reqwest` with default features off and the features in
  [19, Rust](../../../docs/19-stack.md#rust), so TLS is `rustls` only.
- Every request goes through Moonreel's HTTP client, which refuses any host outside the
  "Network endpoints" table of 13. A clippy lint bans the HTTP library outside
  `crates/common` ([15](../../../docs/15-testing.md#network-allow-list)).
- A new host needs a row in that table. Send the user agent `Moonreel/<version>`. No
  telemetry, analytics or crash reports (13, "Privacy").
- `network.proxy` serves Moonreel's own requests. Empty means the environment's proxy
  variables ([09](../../../docs/09-settings.md#advanced)).

## Lints, toolchain and library APIs

- `[workspace.lints]` denies `unsafe_code`. It is allowed back, with a comment saying why,
  only in `crates/player/src/embedded/` and the window glue.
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
- Never log tokens, a URL beyond its scheme, host and first path segment, credentials in
  a URL, a search query at `info`, or a file path outside Moonreel's own folders
  (home becomes `~`) ([10, Logs](../../../docs/10-errors-and-recovery.md#logs)).
- Secrets stay out of the database, logs, events and diagnostics (03, "Security model").

## Tests

- Tests go in the crate's `tests/` folder or a `_test.rs` companion, never an inline
  module ([15](../../../docs/15-testing.md)). Cross-crate tests: `src-tauri/tests/` (03).
- Everything that talks to the outside sits behind a seam a test can replace. Use the
  fakes 15 describes: the `fake-mpv` binary of `crates/player`, a local mock server
  (`wiremock`), a paused Tokio clock.
- Tests run offline: never touch AniList, Kitsu, a tracker or AniSkip.
- A rule written as a table in the documents is tested as a table, error mapping included.

## Other skills

| Change | Skill |
|---|---|
| A command, a host event, a persisted setting or a database migration | `tauri-ipc-feature` |
| Adding, upgrading or removing a crate, a Tauri plugin or the toolchain pin | `dependency-change` |
| A user-visible string, including the strings of a new error code | `i18n-strings` |
| General Rust style | `rust-best-practices`, pinned from outside ([D18](../../../docs/17-decisions.md#d18-agent-skills-the-projects-own-plus-pinned-ones-from-outside-settled)). Ignore its inline test modules and its front matter's request to run `cargo` and `rustc` without a prompt, do not rely on its `Send` and `Sync` table, and take API facts from live documentation. This skill wins where the two disagree (G49) |

## Checks

Run each once at the end ([19](../../../docs/19-stack.md#checks-before-a-change-is-done)).

1. `cargo fmt --all`
2. `cargo clippy --workspace --all-targets --all-features -- -D warnings`
3. The affected tests. Whole workspace: `cargo nextest run --workspace --all-features`
4. If a type that crosses IPC changed: `npm run gen:types` and `npm run gen:commands`
