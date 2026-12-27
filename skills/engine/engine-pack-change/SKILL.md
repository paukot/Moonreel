---
name: engine-pack-change
description: The rules for Moonreel's engine, the part that drives the untouched ani-cli script. Covers the bridge and the menu stand-ins (POSIX shell files), engine packs and pack.json, the signed manifest and its keys, engine fixtures, the steps to take when upstream changes, and the mapping of upstream messages to error codes. Use when creating or editing a file under engine/ (bridges/, shims/, manifest/, fixtures/), when changing the bridge command line, the bridge output protocol, a fallback-mode parser or the upstream-message mapping in crates/engine, when preparing an engine pack for a new ani-cli version, or when docs/04, docs/12 or appendix A must follow such a change.
license: GPL-3.0-or-later
---

# Engine pack change

The rules for what Moonreel owns around ani-cli: the bridge, the menu stand-ins, engine
packs, the manifest and the fixtures. Each
rule names its source (D.. and G.. are in docs/17). Hand off by name: Rust mechanics to
`rust-host-work`; commands, settings and migrations to `tauri-ipc-feature`; strings to
`i18n-strings`; the choice of a managed tool or a CI action to `dependency-change`.

## Read first

| For | Read |
|---|---|
| The contract: packs, both modes, the protocol, exit codes, message mapping | [04](../../../docs/04-engine-ani-cli.md), the whole file |
| What was read from upstream's source, with line numbers | [appendix A](../../../docs/appendix-a-ani-cli-reference.md) |
| The manifest, the escape hatch, keys, procedures | [12, Engine packs](../../../docs/12-updates.md#engine-packs), [Keys](../../../docs/12-updates.md#keys), [Procedures](../../../docs/12-updates.md#procedures) |
| Fixtures, shells, the live check, CI | [15](../../../docs/15-testing.md#engine-fixtures) |
| Engine error codes and automatic recovery | [10](../../../docs/10-errors-and-recovery.md#catalogue) |
| Why the repository holds so little of the source; what is unproven | [13](../../../docs/13-legal-and-distribution.md#measures-built-into-the-design), [appendix B](../../../docs/appendix-b-open-spikes.md) |
| Where files go; rules for every task; D8, D11 and the G rows | [03](../../../docs/03-architecture.md#repository-layout), [AGENTS.md](../../../AGENTS.md), [17](../../../docs/17-decisions.md) |

## Ground rules

| Rule | Source |
|---|---|
| ani-cli does three things for Moonreel: search, episode list, resolve stream links. Never call its `-d`, `-c`, `-N`, `-U`, `-l` or `-D`, or its player launching | G1, [04](../../../docs/04-engine-ani-cli.md#ground-rules), [04](../../../docs/04-engine-ani-cli.md#what-the-engine-deliberately-does-not-do) |
| Never modify the upstream script. It is stored byte for byte and identified by its SHA-256 | [04](../../../docs/04-engine-ani-cli.md#ground-rules) |
| ani-cli has no stable machine interface. Every behaviour the engine depends on is listed (04, appendix A), pinned to a version and tested. A new or changed dependency gets all three in the same change | [04](../../../docs/04-engine-ani-cli.md#ground-rules), [AGENTS.md](../../../AGENTS.md#when-documents-and-reality-disagree) |
| Two modes, tried in this order: bridge mode, then fallback mode | D8, [04](../../../docs/04-engine-ani-cli.md#ground-rules) |
| Do not parse or depend on the site's HTML: a broken scraping function is fixed by upstream. No automatic retry, except once after a bridge mismatch | [04](../../../docs/04-engine-ani-cli.md#what-the-engine-deliberately-does-not-do) |
| Never contact the source site from automation: no test, CI job or script. A run of the real script against the network, the live self-test before a pack release, `npm run canary`, recording fixtures and the live parts of S1, S2 and S22 are run by hand, never by you on your own: only on an explicit request for that specific run | G13, [AGENTS.md](../../../AGENTS.md#rules-that-hold-for-every-task), [15](../../../docs/15-testing.md#live-check-run-by-hand) |
| Never link the site. Never name it in anything a user or the public reads: UI strings, the README, release notes, issue replies, commit subjects, manifest `messages` | G28, [AGENTS.md](../../../AGENTS.md#rules-that-hold-for-every-task), [13](../../../docs/13-legal-and-distribution.md#the-projects-public-face) |
| One exception: the provider key, the word upstream uses in its function names. It appears only where code needs it: bridge files, engine pack IDs, the engine documents. Take it from 04; this skill does not print it | G28, [AGENTS.md](../../../AGENTS.md#rules-that-hold-for-every-task) |
| The upstream script is never committed. CI, the build and the app fetch it from upstream by commit and checksum. The bundled pack's pin is `engine/manifest/bundled.json` | G12, [12](../../../docs/12-updates.md#the-bundled-pack) |
| The provider's recorded pages are a third party's content and stay out of the repository | G29 |

## Shell files

| Rule | Source |
|---|---|
| Files in `engine/bridges/` and `engine/shims/` are POSIX `sh` and pass ShellCheck. Each carries `SPDX-License-Identifier: GPL-3.0-or-later` | [AGENTS.md](../../../AGENTS.md#conventions), [13](../../../docs/13-legal-and-distribution.md#licence) |
| CI runs the real bridge and the real stand-ins under `dash`, `bash --posix` and `busybox sh` on Linux, `/bin/sh` on macOS and Git for Windows `sh.exe`, and asserts the exact protocol output and exit code. Write nothing that works only in bash | [15](../../../docs/15-testing.md#engine-fixtures) |
| Passing under `busybox sh` does not make BusyBox for Windows a runtime. That waits for spike S3 | [04](../../../docs/04-engine-ani-cli.md#what-the-script-needs) |

## Engine packs, the manifest and keys

| Rule | Source |
|---|---|
| A pack is one folder: `ani-cli` (upstream's exact bytes), `moonreel-bridge.sh` (absent in untested packs) and `pack.json` | [04](../../../docs/04-engine-ani-cli.md#the-engine-pack) |
| Its `id` is `<ani-cli version>-<provider>-<bridge revision>`. An untested pack is `untested-<first 12 hex of the script's SHA-256>`. `origin` is `bundled`, `signed` or `untested` | [04](../../../docs/04-engine-ani-cli.md#the-engine-pack) |
| `mode_scope` is `links` or `all`. It comes from the manifest and is confirmed by the bridge's `selftest`. A pack that does not say is treated as `all` | G31, [04](../../../docs/04-engine-ani-cli.md#the-engine-pack) |
| Before every use the engine re-hashes both files against `pack.json` and, for bundled and signed packs, the signed manifest or the build-time list. On a mismatch the pack is not run (`engine.pack_invalid`) | [04](../../../docs/04-engine-ani-cli.md#the-engine-pack), [10](../../../docs/10-errors-and-recovery.md#engine) |
| An untested pack never gets a bridge and runs in fallback mode only. The escape hatch, with its two confirmations and its sanity checks, is the only path to unsigned code. Do not add another | D11, [12](../../../docs/12-updates.md#the-escape-hatch) |
| The manifest is one signed file, `engine-manifest.signed`: a minisign signature, an empty line and the JSON. Its source is `engine/manifest/manifest.source.json`, which has the bundled pack too. Follow the field table: `sequence` goes up by one with each list, which the builder does; `released_at` decides which pack is newer; `state` is `current`, `superseded` or `revoked`; `ani_cli.urls` are upstream's own repository at a fixed commit; `bridge` is absent for a fallback-only pack; unknown fields are ignored. An entry is never deleted, only `superseded` or `revoked` | [12](../../../docs/12-updates.md#the-manifest) |
| A new pack is tested at the source only behind something the user does, never on a timer or at a start | G40, G61, [12](../../../docs/12-updates.md#the-test-of-a-new-pack) |
| Never sign a manifest, push it to the `engine` branch or a mirror, revoke a pack or publish anything. Those are the maintainer's acts, after the maintainer's own live check | G25, [AGENTS.md](../../../AGENTS.md#rules-that-hold-for-every-task), [12](../../../docs/12-updates.md#keys) |
| The maintainer generates and holds every signing key. The manifest key lives only on the maintainer's machine and an offline backup. Never commit a key, and never give CI a step that needs it | [12](../../../docs/12-updates.md#keys), [15](../../../docs/15-testing.md#ci) |
| Manifest tooling goes in `engine/manifest/`. What the app refuses to read, the builder (`rules.mjs`) refuses to build: change both sides together. Tests of manifest handling sign with test keys generated in the test | [03](../../../docs/03-architecture.md#repository-layout), [15](../../../docs/15-testing.md#updates) |

## Bridge mode and fallback mode

Keep every row true when either mode changes.

| Keep true | Source |
|---|---|
| A pack runs in bridge mode when it has a bridge and its `selftest` passed, otherwise in fallback mode | [04](../../../docs/04-engine-ani-cli.md#which-pack-and-mode-is-used) |
| The command line is `sh moonreel-bridge.sh <path to ani-cli> <operation> [arguments…]`, with `selftest`, `search`, `episodes` and `links`. Every operation that could depend on sub or dub takes the mode | [04](../../../docs/04-engine-ani-cli.md#command-line) |
| `selftest` uses no network. It checks everything the bridge is tied to: the `# MAIN` marker, the names and calling conventions of the functions it calls, the `links` variable and its line format, the three assignments. Anything missing is exit 70 | [04](../../../docs/04-engine-ani-cli.md#how-the-bridge-loads-the-script) |
| Output is protocol 1: a header line, tab-separated records with a known tag, then `END` and the record count. Tab, CR and LF inside a title become a space. Lines without a known tag are ignored. A missing `END` or a wrong count is `engine.parse_failed`; zero records with a correct trailer is a valid empty result | [04](../../../docs/04-engine-ani-cli.md#output-protocol-bridge-protocol-1) |
| Exit codes keep their meaning: 0 success, 1 an upstream function failed (message on standard error), 3 no sources for the mode or a failed request in `links`, 64 bad arguments, 69 a program is missing, 70 the script does not match the bridge | [04](../../../docs/04-engine-ani-cli.md#exit-codes) |
| Exit 70 marks the pack fallback-only and repeats the operation once in fallback mode | [10](../../../docs/10-errors-and-recovery.md#automatic-recovery) |
| Fallback mode runs the complete, untouched script and relies only on `-S`, `-e`, `--dub`, `ANI_CLI_PLAYER=debug`, the replaceable menu and the history file in the scratch folder | [04](../../../docs/04-engine-ani-cli.md#fallback-mode), [appendix A](../../../docs/appendix-a-ani-cli-reference.md#what-another-program-can-drive) |
| The stand-in (`engine/shims/rofi` and an identical `dmenu`) writes `PROMPT<TAB><prompt>` and then its standard input to the file named by `MOONREEL_CAPTURE`, prints nothing and exits 1. Listing in fallback mode is capture and abort | [04](../../../docs/04-engine-ani-cli.md#the-menu-stand-in) |
| Both modes return the full link list. Choosing a quality and the exact-match filter are Moonreel's, in Rust, the same in both modes. `ANI_CLI_MODE`, `ANI_CLI_QUALITY` and `ANI_CLI_EXACT` stay unset | G32, [04](../../../docs/04-engine-ani-cli.md#choosing-a-link), [04](../../../docs/04-engine-ani-cli.md#environment) |
| Titles and queries reach the shell only as separate arguments, never inside a command string. Every engine subprocess starts with a cleared environment and exactly the variables in 04's table, in the scratch folder, with standard input closed. The user's real ani-cli history is never touched | [03](../../../docs/03-architecture.md#security-model), [04](../../../docs/04-engine-ani-cli.md#environment) |
| The timeouts, the concurrency limits, the 1 second between process starts and the 2 MB output cap keep the values in 04's table. The source is never asked on a timer | G40, [04](../../../docs/04-engine-ani-cli.md#timeouts-and-limits) |
| A change to the command line, a record, an exit code or a fallback parser changes the shell file, the parser in `crates/engine`, the fixtures and 04 in one change. The documents give no rule for raising `bridge_protocol`: ask before you do | [AGENTS.md](../../../AGENTS.md#when-documents-and-reality-disagree) |

## When upstream changes

From [12](../../../docs/12-updates.md#publishing-an-engine-pack-when-upstream-changes):

1. Read upstream's diff between the last supported commit and the new one. Every line: it
   will run on users' machines. Compare it with the facts 04 relies on, in appendix A.
2. Find the change in the table below. Reuse the bridge unless the scraping functions,
   their names, the `# MAIN` marker or the link line format changed. A new bridge is a new
   folder, `engine/bridges/<provider>-<n>/`.
3. Fixtures for the new version are recorded by hand (next section). Add them and run the
   engine tests.
4. Hand over. The live self-test is run by hand, not by you (G13).
5. After that: add the pack to `engine/manifest/manifest.source.json`, mark the previous one
   `superseded`, take the checksums from the script that was read
   (`build.mjs --pin`), and run `npm run engine:manifest -- --check`. The maintainer builds the
   list, signs it and publishes the one file ([README](../../../engine/manifest/README.md)). Never do
   that part.
6. Correct 04 and appendix A in the same change as the bridge (AGENTS.md).

| Upstream change ([04](../../../docs/04-engine-ani-cli.md#what-changes-when-upstream-changes)) | Effect, and what follows |
|---|---|
| Bug fix inside a scraping function | No effect on either mode. A pack with the new script and the same bridge |
| Function renamed or new provider; `# MAIN` marker removed or code moved above it | The bridge exits 70 and the pack runs in fallback mode. A new bridge, then a pack. A provider switch also invalidates every stored source ref |
| `All links` line format changes | A new bridge. Fallback mode gives `engine.parse_failed` until the app's parser knows the format; if that parser must change, an app release |
| `-S`, `-e`, `--dub` or `ANI_CLI_PLAYER=debug` removed, or the menu hook changes | Fallback mode stops working (menu hook: its listing breaks). An app release; bridge mode only until then |
| A new program the functions call | Exit 69 or an upstream failure. Add the tool to the managed tools and the manifest |
| Script split into several files | The pack format no longer fits. An app release with a new pack format |

## Fixtures

| Kind | Rule ([15](../../../docs/15-testing.md#engine-fixtures)) |
|---|---|
| All of them | Live in `engine/fixtures/`. Engine tests use them and never the source site |
| Recorded outputs, `outputs/<ani-cli version>/` | Recording touches the real site: it is done by hand, or by you only on an explicit request for that run (AGENTS.md). Before a capture is committed, rewrite its URLs to `https://example.invalid/…` with the same shape, so the repository carries no working links |
| What the parsers face | Every fallback-mode parser and the bridge protocol parser are tested against every recorded file of each supported version, and against cut-off output, wrong record counts, titles with tabs and quotes, empty MAL IDs, fractional episodes, a stream URL containing a pipe or `>`, CRLF line endings and 2 MB of noise |
| Fake ani-cli, `fake-ani-cli/<scenario>/ani-cli` | Small scripts with the structure the bridge depends on. Canned data, never the network. Keep the scenarios 15 lists: `ok`, `no-results`, `cloudflare`, `renamed-function` (exit 70), `no-marker` (70), `missing-curl` (69), `slow`, `huge-output`, `dub-missing` (exit 3) and the `fallback` family |
| The real script with a fake network | Maintainer only, before every pack release. Its recorded pages stay in a private folder and are never committed (G29) |

## Mapping upstream messages

| Rule | Source |
|---|---|
| ani-cli reports a problem as coloured text on standard error, then exit 1. Strip ANSI escapes, then match the patterns in 04's table row by row | [04](../../../docs/04-engine-ani-cli.md#mapping-upstream-messages) |
| Anything unmatched, or exit 1 with empty standard error, is `engine.upstream_failed`, with the text kept in `detail` | [04](../../../docs/04-engine-ani-cli.md#mapping-upstream-messages) |
| `No results found!` is an empty result, not an error. `Invalid anime selection` is `engine.result_shifted` in a run with `-S`. Without `-S`, it and `Invalid episode selection` are expected when the capture file holds the list, and `engine.parse_failed` otherwise | [04](../../../docs/04-engine-ani-cli.md#mapping-upstream-messages) |
| Exit codes map without text, except 3: first match the message table, because a failed request also ends in 3, then `engine.no_sources`. 64 is `engine.internal`, 69 `engine.dependency_missing`, a kill on timeout `engine.timeout` | [04](../../../docs/04-engine-ani-cli.md#exit-codes) |
| Every code has a row in the catalogue. Codes are stable: never rename one, add a new one, with its rows in 04 and 10 and its strings (`i18n-strings`). The mapping is tested as a table, row by row | [10](../../../docs/10-errors-and-recovery.md#catalogue), [15](../../../docs/15-testing.md#principles) |

## Spikes first

Do not build on a claim below as fact (AGENTS.md). Its spike runs first, the result goes
into appendix B, the documents are corrected, then code is written. S1, S2 and S22 are
closed for Linux: made-up pages, and one live run with one show on 2026-12-26. Their
results name what that run did not show.

| Unproven claim | Spike |
|---|---|
| Bridge mode under the macOS and Git for Windows shells, and against the real source with plain curl | [S1](../../../docs/appendix-b-open-spikes.md#s1-bridge-loading) |
| Fallback mode on macOS and Git Bash (does it find an extension-less script?) | [S2](../../../docs/appendix-b-open-spikes.md#s2-fallback-mode-stand-in) |
| Which Git for Windows package is enough; which curl-impersonate build ships the names the script looks for | [S3](../../../docs/appendix-b-open-spikes.md#s3-windows-shell-runtime), [S13](../../../docs/appendix-b-open-spikes.md#s13-curl-impersonate) |

## Checks

From [19](../../../docs/19-stack.md#checks-before-a-change-is-done). Run each once, after
the last edit.

| Changed | Run |
|---|---|
| `engine/manifest/` | `npm run engine:manifest -- --check`, `npm test`, `cargo nextest run -p moonreel-updates --all-features` |
| `engine/` shell files | `sh -n`, ShellCheck, the shell-fixture tests, which run inside `cargo nextest` ([15](../../../docs/15-testing.md#ci)) |
| Rust: parsers, the message mapping, pack handling | `cargo fmt --all`, then `cargo clippy --workspace --all-targets --all-features -- -D warnings`, then the affected tests; the whole workspace with `cargo nextest run --workspace --all-features` |
