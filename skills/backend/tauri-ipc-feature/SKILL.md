---
name: tauri-ipc-feature
description: Add, rename or remove a Moonreel Tauri command, a moonreel:// host event, a persisted setting or a SQLite migration, end to end. Covers the owning crate, the command contract, error codes, generated IPC types, the hand-written wrapper, the mock fixture and the tests. Use when a change touches a command or the handler list in src-tauri/, a Rust type that crosses IPC, an event name or payload, a key in docs/09-settings.md, a file in crates/storage/migrations/, a wrapper in src/api/commands/, the generated files in src/api/bindings/ or a command's fixture in src/api/mocks/.
license: GPL-3.0-or-later
---

# Tauri IPC feature

Use this checklist for a change that crosses the border between the Rust host and the
page, or that changes what Moonreel stores. Where a path below
is not in the repository it is the planned one from the
[repository layout](../../../docs/03-architecture.md#repository-layout).

## Read first

| For | Read |
|---|---|
| Modules, command and event tables, `CommandError`, security | [03-architecture.md](../../../docs/03-architecture.md#ipc-contract) |
| Typed IPC steps, crate features, checks | [19-stack.md](../../../docs/19-stack.md#typed-ipc) |
| Database, migrations, settings rows, secrets | [07-data-and-storage.md](../../../docs/07-data-and-storage.md#database) |
| Every settings key, and the rules for all settings | [09-settings.md](../../../docs/09-settings.md) |
| Error principles and the code catalogue | [10-errors-and-recovery.md](../../../docs/10-errors-and-recovery.md#catalogue) |
| Tests that must exist | [15-testing.md](../../../docs/15-testing.md#storage) |
| D15, D17, G17, G41, G44, G47, G50 | [17-decisions.md](../../../docs/17-decisions.md) |

Little of the stack document has been compiled. Look up every Tauri, sqlx and ts-rs API
in the live documentation tool (Context7), with the version from the lock file, not from
memory or a skill's examples ([19](../../../docs/19-stack.md#how-to-read-the-tables)).

## 1. Place the logic

- Business rules go in the owning crate under `crates/`, which returns its own
  `thiserror` enum ([03](../../../docs/03-architecture.md#modules), AGENTS.md). Shared
  IDs, the error type, time and paths are in `crates/common` (03, Repository layout).
- The command goes in the host (`src-tauri/`, crate `moonreel-desktop`). The host is
  glue only: it registers commands, holds `AppState` and forwards module events to the
  WebView. No business rule lives there (03, Modules).
- Each module owns its tables. Other modules go through its API, not its tables
  ([03, rule 4](../../../docs/03-architecture.md#one-picture)).

## 2. Command contract

- Name it `<module>_<verb>` in snake case. Keep its row in the Commands table of
  [03](../../../docs/03-architecture.md#commands) current in the same change (AGENTS.md).
- Module APIs are `async`. Blocking work (walking a folder, writing a file) runs through
  `spawn_blocking`. SQLite is reached through sqlx, which is async
  ([03](../../../docs/03-architecture.md#process-and-threading-model)).
- Return `Result<T, CommandError>`: a `code`, optional `params`, `retryable`, optional
  `detail`. `detail` is English, for logs and the diagnostics view only. Rust returns
  codes, never user text ([10](../../../docs/10-errors-and-recovery.md#principles)).
- Take the code from the [catalogue](../../../docs/10-errors-and-recovery.md#catalogue).
  Codes are stable: never rename one, add a new one with its catalogue row. Hand its
  strings (`errors.<code>.title`, `.body`, optional `.action`) to `i18n-strings`.
- No command takes a path from the frontend (G41). The user picks a path in an OS dialog
  opened in Rust, as in `settings_choose_path(key)`. The frontend names a file by its
  database ID ([03](../../../docs/03-architecture.md#security-model)).
- Dialogs, updates, notifications and opening links are Rust commands (G44). Install no
  `@tauri-apps/plugin-*` package, and grant the WebView no `shell`, `fs` or `http`
  plugin permission in `src-tauri/capabilities/` (03, Security model). A link opens
  through `app_open_external(url)`, for allow-listed hosts only (03, Commands).

## 3. Events

- Name it `moonreel://<module>/<topic>` ([03](../../../docs/03-architecture.md#events)).
- The module raises the event; the host forwards it to the WebView. The payload is a
  generated type (section 4). Keep the rates in the Events table and add the new row.

## 4. Typed IPC, in order

From [Typed IPC](../../../docs/19-stack.md#typed-ipc) (D17). Never edit a generated file
by hand. Generated files are committed. CI regenerates the types and fails on a change.

1. Every type that crosses IPC (arguments, results, event payloads, `CommandError`)
   derives the `serde` traits and `ts_rs::TS` with `#[ts(export)]`.
2. `.cargo/config.toml` sets `TS_RS_EXPORT_DIR` to `src/api/bindings` (relative) and
   `TS_RS_LARGE_INT` to `number`. Times are Unix seconds, which fit.
3. Run `npm run gen:types`. It runs the export tests (`cargo test export_bindings`).
4. Add, rename or remove the command in `tauri::generate_handler![…]`, in the list of
   `src-tauri/build.rs` and, as `allow-<command>`, in `src-tauri/capabilities/main.json`:
   without the last two the page is refused. Wrap its body in `guarded`, so that a panic
   reaches the page as `app.internal`. Then run
   `npm run gen:commands`. It writes `src/api/commands.generated.ts`. A Rust test
   asserts that the file is current.
5. Write the wrapper by hand in `src/api/commands/<module>.ts`: one per command, typed
   with the generated types. The `satisfies Record<CommandName, …>` check fails the
   build when a command has no wrapper or a wrapper has no command.
6. For an event, declare its name as a `const …_EVENT: &str` in Rust and run
   `npm run gen:commands`, which writes `src/api/events.generated.ts`. Give the name its
   payload type in `src/api/events.ts`: the type check fails without one.
7. Add a fixture for the command in `src/api/mocks/` (G47); the type check fails without
   one. `npm run dev:mock` answers every command from those files, and component tests use
   the same fixtures.

## 5. Settings

- Add the key to its page table in [docs/09](../../../docs/09-settings.md) (dotted
  name, type, default, notes), or to "Internal keys" there when it has no control.
- It is a row in `settings`: the dotted name as key, JSON as value. A missing row means
  the default ([07](../../../docs/07-data-and-storage.md#settings-storage)). Unknown
  keys are ignored and kept (09).
- Validate type and range in Rust in `settings_set`, and reject a bad value with
  `app.setting_invalid`. Never trust the frontend's validation alone (09).
- A path setting is picked in the OS dialog opened in Rust and stored as an absolute
  path. A change applies immediately. The host keeps a typed in-memory copy and emits
  no event; the page refetches through the query cache after `settings_set` (07, 09).

## 6. Migrations

1. Add the next numbered file, `crates/storage/migrations/NNNN_name.sql`, applied in
   order in its own transaction ([07](../../../docs/07-data-and-storage.md#migrations)).
2. The project's runner in `crates/storage` applies it and stores the current number in
   `PRAGMA user_version` (G50). sqlx's migrator is not used; its `migrate` and `macros`
   features stay off ([19](../../../docs/19-stack.md#rust)).
3. Before any migration is applied to an existing database, the runner writes a copy
   with `VACUUM INTO` to the full path `<data>/moonreel.db.bak-<old version>`, by way of
   a temporary name, and keeps the newest two (G50). Never pass a bare file name: SQLite
   resolves it against the working directory (07). A failed migration is `storage.migration_failed`; the previous data is kept (10).
4. A database with a higher version than the app knows is opened read-only
   (`storage.newer_schema`). Never downgrade data (07).
5. Write the test: start from the previous schema with sample rows, migrate, assert
   ([15](../../../docs/15-testing.md#storage)). It goes in the crate's `tests/` folder
   or a `_test.rs` companion, never an inline module.
6. Times are UTC, stored as integer Unix seconds unless noted. JSON columns hold UTF-8
   JSON text (07). Update the schema listing in 07 in the same change (AGENTS.md).

## 7. SQLite access and secrets

- SQL lives in the typed repositories of `crates/storage`. Use sqlx's runtime functions
  (`sqlx::query`, `query_as`, `query_scalar`), never its compile-time macros: building
  must need no database (D15).
- Writes go through the pool of one connection, reads through the small read-only pool,
  both in WAL mode. Keep `foreign_keys = ON`, `synchronous = NORMAL` and the busy
  timeout of 5 s ([07](../../../docs/07-data-and-storage.md#database)).
- Tracker tokens go through the `keyring` crate (G17). They never appear in the database
  (so never in a setting), logs, events or diagnostics
  ([07](../../../docs/07-data-and-storage.md#secrets)).
- The `keyring` back ends and the no-keychain case are unproven: run spike S15 first
  ([appendix B](../../../docs/appendix-b-open-spikes.md#s15-keychain-on-steam-deck)).

## Hand-offs

- Other Rust (async work, subprocesses, HTTP, errors, logging, unsafe): `rust-host-work`.
- The screen side (routes, queries, stores, host events in the page, states, tests):
  `frontend-screen`. Query keys mirror command names (03): rename both together.
- Strings: `i18n-strings`. Looks: `moonreel-ui`. A new dependency: `dependency-change`.

## Checks

Run each once, after the last edit, for the areas the change touched
([19](../../../docs/19-stack.md#checks-before-a-change-is-done)).

| Changed | Run |
|---|---|
| Rust | `cargo fmt --all`, then `cargo clippy --workspace --all-targets --all-features -- -D warnings`, then the affected tests; the whole workspace with `cargo nextest run --workspace --all-features` |
| Types that cross IPC, or a command | `npm run gen:types`, `npm run gen:commands` |
| `src/` (wrappers, fixtures) | `npm run lint`, `npm run typecheck`, `npm test`, `npm run format:check` |
| `src/locales/` (a new code or setting brought strings) | `npm run i18n:check` |
