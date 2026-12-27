---
name: dependency-change
description: Add, upgrade or remove anything Moonreel is built with or downloads for the user (npm packages, Rust crates and their features, Tauri plugins, CI actions, the Rust and Node pins, managed tools, third-party agent skills) so that the stack document, the licence list and the lock files stay true. Use when a change touches package.json, Cargo.toml, a lock file, rust-toolchain.toml, .nvmrc, skills-lock.json, a CI workflow file or a tool entry in the engine manifest, when reviewing a Dependabot pull request, and before proposing any new library.
license: GPL-3.0-or-later
---

# Changing a dependency

Follow this before anything is added to, upgraded in or removed from what Moonreel is
built with or downloads for the user. The app must be able to show what is in it (G48).
Code that uses the dependency follows `rust-host-work` or `frontend-screen`.

## Read first

| For | Read |
|---|---|
| Every package, version, status and feature set | [19-stack.md](../../../docs/19-stack.md), whole file |
| Supply-chain rules | [19, Dependencies and the supply chain](../../../docs/19-stack.md#dependencies-and-the-supply-chain) |
| Pinned skills: the tooling, and how one is added | [19, Agent skills](../../../docs/19-stack.md#agent-skills) |
| Licence, third-party list, bundled binaries | [13, Licence](../../../docs/13-legal-and-distribution.md#licence) |
| What a package carries, needs at run time and at build time | [11, Packages](../../../docs/11-platforms-and-packaging.md#packages), [11, Build](../../../docs/11-platforms-and-packaging.md#build) |
| Managed tools, keys | [11, Managed installs](../../../docs/11-platforms-and-packaging.md#managed-installs), [12, Managed tools](../../../docs/12-updates.md#managed-tools), [12, Keys](../../../docs/12-updates.md#keys) |
| D2, D9, D12, D15 to D18, G11, G27, G44, G48 to G50 | [17-decisions.md](../../../docs/17-decisions.md) |
| Unproven facts (S3, S13, S15, S23) | [Appendix B](../../../docs/appendix-b-open-spikes.md) |
| Rules for every task | [AGENTS.md](../../../AGENTS.md) |

## Who decides

- 19-stack.md is the only place where package names and versions are decided. Where
  another document disagrees about a library, 19 is right.
- **Fixed** rows change only with a new entry in 17-decisions.md, in the same change.
  Rows behind a Settled decision (D9 Tauri 2 and React, D15 `sqlx`, D16 Base UI, D17
  `ts-rs`) are not reopened by an agent: ask, do not swap (AGENTS.md).
- **Default** rows may be swapped for an equivalent. Say why in the pull request
  ([How to read the tables](../../../docs/19-stack.md#how-to-read-the-tables)).
- Versions in 19 are a floor, and only what the lock files hold has been compiled. If a version or a
  feature name does not build, correct the row in the same change (AGENTS.md).
- The [watch list](../../../docs/19-stack.md#watch-list) is read again at the start of
  each roadmap phase: Tauri 3, `tauri-specta` 2.0, `keyring` 5, `oxfmt` 1.0, the React
  Compiler. Nothing on it is in the tables yet.

## Before adding or upgrading

1. **Needed at all?** Left out on purpose: a component workshop, an animation library,
   a form library, a date library, any HTTP client
   ([19, Frontend](../../../docs/19-stack.md#frontend), "Deliberately absent").
2. **Licence.** Allowed: MIT, Apache-2.0 (also with the LLVM exception), BSD-2-Clause,
   BSD-3-Clause, ISC, Zlib, Unicode-3.0, MPL-2.0, LGPL-2.1, CC0-1.0, Unlicense, and
   OFL-1.1 for fonts. Anything else stops the build until docs/13 has an answer. Do not
   widen the list to get a build through (D12, G48).
3. **Upkeep.** Read the date of the last release and the advisories on the registry. 19
   turned down packages with no release for years and a release candidate
   ([what was found](../../../docs/19-stack.md#what-checking-the-registries-changed)).
4. **Live documentation.** Read the API in the live documentation tool (Context7) at the
   version that will be in the lock file. Not memory, not a skill's examples (19, rule 1).
5. **Spikes.** Where a row points at a spike, run it and write its result into appendix
   B before the dependency goes in (AGENTS.md). `webdriverio` with `tauri-driver` waits
   for S23. `keyring` back ends wait for the keychain spike
   S15. `sevenz-rust2` is added only if S3 keeps the Git for Windows portable build or
   the pinned mpv build for Windows is a 7z archive.

## Bans

| Banned | Source |
|---|---|
| `openssl-sys` and `native-tls`: `cargo-deny` bans both. One TLS stack | G48, [19](../../../docs/19-stack.md#dependencies-and-the-supply-chain) |
| Git dependencies: crates come from crates.io only | G48 |
| Any `@tauri-apps/plugin-*` package in the frontend. Tauri plugins are crates only, and the WebView gets no plugin permission | G44, [19](../../../docs/19-stack.md#frontend) |
| An HTTP client in the frontend; CSS-in-JS; fonts fetched from the network | [19, Frontend](../../../docs/19-stack.md#frontend) |
| pnpm, yarn, bun; Python | [19, Toolchain](../../../docs/19-stack.md#toolchain), AGENTS.md |
| A dependency that sends telemetry, or that contacts a host outside the "Network endpoints" table. Nothing else is ever contacted | D2, [13](../../../docs/13-legal-and-distribution.md#network-endpoints) |

## Features, versions and the toolchain

- Enable exactly the features the row lists. Keep `default-features = false` where the
  row has it (`sqlx`, `reqwest`, `jiff`). `sqlx` keeps `migrate` and `macros` off
  (D15, G50). Feature names for `sqlx`, `reqwest`, `process-wrap` and `libmpv2` were read
  from the registry only: confirm them in live documentation.
- `windows` stays on the version Tauri uses, and Tauri on the 2.13 line.
- Rust is pinned in `rust-toolchain.toml`, Node in `.nvmrc`. Bump Rust by hand, in its
  own commit, never as a side effect ([Toolchain](../../../docs/19-stack.md#toolchain)).

## Recording the change

1. Commit the lock file with `package.json` or `Cargo.toml`. Lock files are honoured:
   `cargo … --locked` and `npm ci` (G48).
2. Update the row in 19-stack.md; it writes crate versions as `major.minor`. If you
   read an API in live documentation, mark the row checked and add it to the list at the
   end ([what "checked" covered](../../../docs/19-stack.md#what-checked-covered)).
3. Update the third-party list with the licence as read at the locked version
   ([13](../../../docs/13-legal-and-distribution.md#third-party-components)).
4. Anything bundled inside a package meets the obligation in its row there: licence
   text, notice, source. A GPL or LGPL binary not built here is recorded with its source
   in `THIRD-PARTY-SOURCES.md`. Never a "nonfree" FFmpeg build (13, Licence).
5. A new system library changes the dependency lists and build packages in 11.
6. Removing: delete the row in 19 and the entry in 13 in the same change.

## CI actions

- Pin every action by commit. Every job states its `permissions`. The release job runs
  in a protected environment (G48; 19, supply chain).
- No job reaches anything but package registries and GitHub or holds the manifest key
  ([15, CI](../../../docs/15-testing.md#ci)). None touches the source site (AGENTS.md).
- Review every workflow change with the pinned skill `github-actions-hardening`, a
  review-only checklist (D18).
- Dependabot opens grouped weekly pull requests for cargo, npm and GitHub Actions (19).
  Each is a dependency change: this skill applies to it.

## Managed tools

| Rule | Source |
|---|---|
| yt-dlp, ffmpeg, mpv, the Windows shell runtime and curl-impersonate are not in `package.json` or `Cargo.toml`. Each is an entry under `tools` in the signed engine manifest, whose format and tooling belong to `engine-pack-change` | [12](../../../docs/12-updates.md#the-manifest) |
| An entry (per tool, OS and architecture) pins version, URLs, SHA-256, size, archive type, what is kept of the archive, its unpacked size and the path of each program. URLs point at the tool's own release page; nothing is re-hosted | [11](../../../docs/11-platforms-and-packaging.md#managed-installs), G11, G27 |
| Change a pin when a release matters (a security fix, a yt-dlp change needed for HLS). Otherwise pins are reviewed every three months | [12](../../../docs/12-updates.md#updating-tool-pins) |
| You prepare the entry. The maintainer signs and pushes: the manifest key is never in CI | [12, Keys](../../../docs/12-updates.md#keys), AGENTS.md |
| A newer pin shows as "Update available" on the Tools page: a click, never automatic. System copies are never touched | [12](../../../docs/12-updates.md#managed-tools) |
| mpv is never downloaded on Linux. No tool's own self-updater is ever run | G11, [11](../../../docs/11-platforms-and-packaging.md#managed-installs) |
| Builds marked **check** in 11 are from memory: verify them when the manifest is first written (S3 for the shell runtime, S13 for curl-impersonate) | [11](../../../docs/11-platforms-and-packaging.md#managed-installs) |

## Third-party skills

1. Read every file of the skill at the commit to be pinned. Its API examples never
   outrank live documentation, and a project skill wins where the two disagree (G49).
2. Turn it down if it downloads or runs a program, installs hooks or changes agent
   settings, fetches its instructions from the network at run time, states facts that
   are wrong for this stack, or only repeats what live documentation gives (D18).
3. Install it from that commit, not from the default branch, with the command in
   [19, Agent skills](../../../docs/19-stack.md#agent-skills). `skills-lock.json` pins it
   by commit and content hash; its content is not committed. A new commit is a new pin:
   read it in full again. Never edit a pinned skill (AGENTS.md).
4. D18 lists the pinned set. Write down there what the skill is for and where it does
   not apply. Adding or dropping one changes a Settled decision: ask first.
5. `node scripts/skills.mjs install` restores the pinned skills from the lock file, with
   a pinned version of the `skills` command-line tool, and relinks the project skills
   (also `npm run skills:install`).

## Checks

Run each once, after the last edit
([19](../../../docs/19-stack.md#checks-before-a-change-is-done)). CI also runs
`cargo deny check advisories` and `npm audit --omit=dev`.

| Changed | Run |
|---|---|
| A dependency | `cargo deny check`, `npm run licenses:check` |
| `skills/` or `skills-lock.json` | `npm run skills:check`. It is offline and fails when a skill is missing, when a pinned skill is not tied to a full commit, or when a file of a pinned skill differs from its hash |
| Rust | `cargo fmt --all`, then `cargo clippy --workspace --all-targets --all-features -- -D warnings`, then the affected tests; the whole workspace with `cargo nextest run --workspace --all-features` |
| `src/`, scripts, frontend configuration | `npm run lint`, `npm run typecheck`, `npm test`, `npm run format:check` |
