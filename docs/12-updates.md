# 12. Updates

Three things update on separate tracks, so that a change in ani-cli's source never needs
an app release ([D11](17-decisions.md)).

| Track | What | How often it changes | Trust | Installs |
|---|---|---|---|---|
| The app | Moonreel itself | Weeks to months | Tauri updater signature | On a click |
| Engine packs | An ani-cli version plus its bridge | Whenever upstream changes; several times in some months | Signed manifest | Automatically (setting) |
| Managed tools | yt-dlp, ffmpeg, mpv, the Windows shell runtime, curl-impersonate | Rarely | Checksums inside the signed manifest | On a click |

Plus one unsigned path the user must choose: [the escape hatch](#the-escape-hatch).

The repository is <https://github.com/paukot/Moonreel>.

## The app

Tauri's updater plugin (facts from Tauri 2's documentation, read 2026-12-25).

**Configuration**

```json
{
  "bundle": { "createUpdaterArtifacts": true },
  "plugins": {
    "updater": {
      "pubkey": "<contents of the updater public key>",
      "endpoints": ["https://github.com/paukot/Moonreel/releases/latest/download/latest.json"]
    }
  }
}
```

The endpoint serves a static JSON file produced by the release build:

```json
{
  "version": "1.2.0",
  "notes": "…",
  "pub_date": "2027-03-01T12:00:00Z",
  "platforms": {
    "linux-x86_64":   { "signature": "<.sig contents>", "url": "https://github.com/paukot/Moonreel/releases/download/v1.2.0/Moonreel_1.2.0_amd64.AppImage" },
    "windows-x86_64": { "signature": "…", "url": "…/Moonreel_1.2.0_x64-setup.exe" },
    "darwin-aarch64": { "signature": "…", "url": "…/Moonreel.app.tar.gz" },
    "darwin-x86_64":  { "signature": "…", "url": "…/Moonreel.app.tar.gz" }
  }
}
```

**Channels.** GitHub's "latest release" skips pre-releases, so:

| Channel | Endpoint | Used by |
|---|---|---|
| `stable` | `…/releases/latest/download/latest.json` | 1.0 and later, by default |
| `beta` | `https://raw.githubusercontent.com/paukot/Moonreel/release-channels/beta.json` (a file on a branch, rewritten by the release job for every pre-release and release) | All builds before 1.0; opt-in afterwards (`updates.channel`) |

The channel endpoint is chosen at run time through the updater's builder; the config file
holds the stable one.

**Behaviour**

1. Check 30 s after start and then every 24 h while open, if `updates.app_auto_check` is
   on. "Check now" in Settings → About always works.
2. A newer version raises the banner "Moonreel 1.2.0 is available" with
   [Install and restart] and a "What's new" link. The link opens a dialog with the
   release notes and the buttons [Install and restart], [Skip this version] and [Later].
3. Installing downloads the artifact, verifies its signature against the public key, and
   replaces the app. It never happens without a click, and never while a download job is
   in an active state unless the user confirms ("2 downloads will pause and resume after
   the restart").
4. Install kinds that cannot self-update (`system`, `portable`;
   [11](11-platforms-and-packaging.md#install-kinds)) get the same banner with
   [Open download page] and the "What's new" link; the dialog offers [Open download
   page], [Skip this version] and [Later].
5. Downgrades are never offered.
6. The data schema may migrate on first start of the new version
   ([07](07-data-and-storage.md#migrations)); a backup is taken first.

**Release notes** shown in the app come from the `notes` field, written in plain
language for users, in English. Translated notes are out of scope for 1.0. The release script
fills the field, and the text of the GitHub release, with the version's entry in the changelog.

### Changelog

[CHANGELOG.md](../CHANGELOG.md) is the one place where changes are written down for users
([G53](17-decisions.md)). It is built into the app and shown under Settings → About →
"What's new", so it works offline and never names a version that is not installed.

- Every merge into `main` has an entry, newest first. Its heading is the date until the first
  tagged release, and the version with its date from then on: `## 0.1.0 (2027-03-01)`.
- An entry is an optional sentence or two, then short points under `### New`, `### Improved` and
  `### Fixed`, about ten in all. Only what a user notices is listed. Headings, paragraphs and
  points are all the file uses, so no Markdown renderer is needed: a script turns it into data
  at build time and fails on anything else.
- The page shows the newest entry open and the older ones folded.
- At about 1 KB for each version the file stays small. If it ever reaches 200 KB, the entries
  of old major versions move to a file of their own that is not built in.
- The rules of [13](13-legal-and-distribution.md#the-projects-public-face) hold for it.

## Engine packs

### The manifest

One JSON file plus a detached minisign signature, served as static files.

Locations, tried in order until one verifies (the list is compiled into the app):

1. `https://raw.githubusercontent.com/paukot/Moonreel/engine/manifest.json` (branch
   `engine` of the main repository) and `manifest.json.minisig` beside it.
2. A mirror on a second host (optional; see the takedown plan in
   [13](13-legal-and-distribution.md#if-the-repository-is-taken-down)).

Because the file is signed, a mirror does not need to be trusted.

```json
{
  "schema": 1,
  "sequence": 42,
  "generated_at": "2026-12-25T18:00:00Z",
  "packs": [
    {
      "id": "5.2.4-miruro-1",
      "ani_cli_version": "5.2.4",
      "ani_cli_commit": "<40 hex>",
      "provider": "miruro",
      "mode_scope": "links",
      "ani_cli": {
        "urls": ["https://raw.githubusercontent.com/pystardust/ani-cli/<commit>/ani-cli"],
        "sha256": "<hex>", "size": 31234
      },
      "bridge": {
        "protocol": 1,
        "urls": ["https://raw.githubusercontent.com/paukot/Moonreel/<commit>/engine/bridges/miruro-1/moonreel-bridge.sh"],
        "sha256": "<hex>", "size": 2710
      },
      "min_app_version": "0.1.0",
      "max_app_version": null,
      "selftest_title": "one piece",
      "released_at": "2026-11-27T10:00:00Z",
      "state": "current",
      "notes": "Follows upstream's switch to a new source."
    }
  ],
  "tools": {
    "yt-dlp": [
      { "version": "2026.11.30", "os": "windows", "arch": "x86_64",
        "urls": ["https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.30/yt-dlp.exe"],
        "sha256": "<hex>", "size": 18000000, "archive": "none", "bin": "yt-dlp.exe" }
    ]
  },
  "upstream": {
    "untested_url": "https://raw.githubusercontent.com/pystardust/ani-cli/master/ani-cli"
  },
  "messages": [
    { "id": "2026-12-source-outage", "level": "warn",
      "min_app_version": null, "max_app_version": null,
      "text": { "en": "The source site is having problems. Nothing needs to be done." },
      "until": "2026-12-28T00:00:00Z" }
  ]
}
```

| Field | Rule |
|---|---|
| `schema` | The app ignores a manifest with a schema number it does not know (and keeps the last good one). |
| `sequence` | Must be greater than or equal to the last accepted value (`engine.manifest_sequence`). A lower value is refused (`updates.manifest_rollback`). |
| `packs[].state` | `current`, `superseded` (kept installable for pinning), `revoked` (must not run; an installed copy is disabled). |
| `packs[].min_app_version`, `max_app_version` | A pack outside the running app's range is not installed; if it is the newest, the app says an app update is needed. |
| `packs[].ani_cli.urls` | Upstream's own repository at a fixed commit ([G12](17-decisions.md)). The checksum pins the bytes. |
| `packs[].bridge` | Absent for a pack that should run in fallback mode only. |
| `packs[].mode_scope` | `links` or `all`: whether sub/dub changes search results and episode lists for this provider ([04](04-engine-ani-cli.md#the-engine-pack)). Copied into `pack.json`. |
| `tools` | See [11](11-platforms-and-packaging.md#managed-installs). `archive` is `none`, `zip`, `tar.gz`, `tar.xz` or `7z`. |
| `upstream.untested_url` | Where the escape hatch fetches from. The same URL is compiled into the app and used when no manifest can be read. Only `https://raw.githubusercontent.com/pystardust/ani-cli/` URLs are accepted. |
| `messages` | Short notices from the project, shown as a banner. Text only, no markup, no links other than to the project's own pages. Used for "the source is down, do nothing" so users stop reinstalling. |

Unknown fields are ignored, so fields can be added without a schema bump.

### Verification

- Signature scheme: minisign (Ed25519), verified in Rust with a pure-Rust verifier.
- The app carries **two** public keys: the current one and a spare. A manifest is valid if
  either verifies it. Rotation: start signing with the spare, ship an app release that
  adds a new spare and drops the old key.
- Order of checks: download both files (size limit 1 MB) → verify signature over the
  exact bytes → parse → check `schema` and `sequence` → accept and store as
  `<data>/engine/manifest.json`.
- A manifest that fails any check is discarded; the stored one stays in use.
- Every file fetched because of the manifest is checked against its SHA-256 before use.

### Checking and installing

1. Check at start (after the window is up) and every `engine.manifest_interval_h` hours.
   Also on "Check now" and when the health banner's button is pressed.
2. Pick the candidate: the newest pack by `released_at` whose state is `current` and
   whose app-version range includes this app.
3. If it is not installed and `engine.auto_update` is on (or the user pressed the
   button): download script and bridge to a temporary folder, verify both checksums,
   write the pack folder and `pack.json` ([04](04-engine-ani-cli.md#the-engine-pack)).
4. Run the self-test on the new pack.

   | New pack | Current pack | Result |
   |---|---|---|
   | Passes | any | New pack becomes active. Toast "Engine updated". Source refs for a different provider are dropped. |
   | Fails | Working | Keep the current one active; keep the new one installed; test it again at the next check |
   | Fails | Not working | Activate the new one anyway (it is the latest signed word); keep the health banner |

5. Keep the active pack and the previous one; remove older packs unless pinned.
6. A pack marked `revoked` is disabled at once; if it was active, the newest non-revoked
   installed pack takes over.
7. `engine.pinned_pack` stops steps 2–5 from switching the active pack. Revocation still
   applies. The engine page shows that a pin is in force.

### The bundled pack

Each app build includes one pack in its resources, fetched by the build from the commit
and checksums in `engine/manifest/bundled.json` ([G12](17-decisions.md)). On first run
it is copied to `<data>/engine/packs/`. The app therefore works without reaching the
manifest, as long as the bundled script still matches the source site.

The installed copy has to be the one of the running build. Before it is used at a start:

1. Its `pack.json` is compared with the build-time list, field by field, and both files with
   the list's checksums. If all of it fits, the copy is used as it is.
2. Otherwise the pack in the app's resources gets the same check. If it fails, nothing is
   copied and the engine reports `engine.pack_invalid` (`engine.no_pack` when this build carries
   no pack).
3. It is copied to a folder beside the others, checked there, moved into the place of the old
   copy and checked again. An update, a damaged file and a changed file are all repaired this
   way, and at no point is a file run or kept because of its name alone.
4. Folders of bundled packs of other builds are deleted with their rows in `engine_packs`:
   their checksums left with those builds, so nothing can vouch for them any more. Packs of
   other origins stay.

`bundled.json` is one pack in the shape of a [manifest](#the-manifest) entry, without the
fields that only a choice between packs needs (`max_app_version`, `released_at`, `state`,
`notes`). Its bridge comes from the repository, so `bridge` has a `path` from the root
instead of `urls`:

```json
{
  "id": "5.2.4-miruro-1",
  "ani_cli_version": "5.2.4",
  "ani_cli_commit": "<40 hex>",
  "provider": "miruro",
  "mode_scope": "links",
  "ani_cli": { "urls": ["<as in the manifest>"], "sha256": "<hex>", "size": 34145 },
  "bridge": { "protocol": 1, "path": "engine/bridges/miruro-1/moonreel-bridge.sh",
              "sha256": "<hex>", "size": 3965 },
  "min_app_version": "0.1.0",
  "selftest_title": "one piece"
}
```

`npm run engine:fetch` downloads the script, compares size and SHA-256 of both files and
writes the pack folder to `engine/bundled/<id>/`, which Git ignores. `crates/engine` compiles
the same file in as the build-time list that a `bundled` pack is checked against.

## The escape hatch

For when playback is broken, no signed pack fixes it, and nothing new has been published
yet ([D11](17-decisions.md), F-ENG-3).

**When the button is offered.** Always on Settings → Engine, under "Having trouble?". In
the health banner only when a manifest check within the last hour found nothing newer
than the active pack.

**What happens**

1. A dialog explains, and only [Download and check] proceeds:

   > **Try the newest ani-cli?**
   > Moonreel normally runs a version of ani-cli that its maintainer has checked. This
   > downloads the newest version straight from ani-cli's authors and runs it on your
   > computer **before anyone has checked it for Moonreel**. It is the same script that
   > terminal users get from `ani-cli -U`. It may fix playback, or it may not work with
   > Moonreel at all.

2. Fetch `untested_url` over HTTPS (limit 300 KB, 20 s).
3. Sanity checks; any failure stops with `updates.untested_rejected`:
   - starts with `#!/bin/sh`;
   - contains a line `version_number="<digits and dots>"`;
   - is valid UTF-8 with no NUL bytes.
4. If its SHA-256 equals an installed signed pack's script: say "You already have the
   newest version" and stop.
5. Show what was fetched: version, SHA-256, size, a link to upstream's commit history,
   and [Use this version] / [Discard].
6. On confirmation: write a pack with id `untested-<first 12 hex>`, origin `untested`, no
   bridge, and its row in `engine_packs`. That row, with the SHA-256 shown in step 5, is the
   record of the user's acceptance: the engine runs an untested script only when its checksum
   is in such a row, whatever the `pack.json` beside it says. Nothing but this confirmation
   writes it. Run the self-test in fallback mode.
7. Passes → the pack becomes active. Fails → it stays installed but inactive, and the
   dialog says the newest script did not work either.

**While an untested pack is active**

- A persistent "Untested engine" chip in the top bar links to the engine page.
- The engine runs in fallback mode only (no bridge is ever paired with an unreviewed
  script).
- At every manifest check, a signed pack whose `ani_cli_version` is equal or newer
  replaces it automatically, even if `engine.auto_update` is off, and the untested pack
  is deleted. A toast says so.
- [Remove untested engine] on the engine page goes back to the newest signed pack.

This path is the only way Moonreel ever executes code that is not covered by a signature
or a build-time checksum, and it cannot happen without the two confirmations above.

## Managed tools

Covered in [11](11-platforms-and-packaging.md#managed-installs). Update rules:

- The Tools page shows "Update available" when the manifest lists a newer version than
  the managed copy. Updating is a click, never automatic, except that a tool below the
  minimum version in [11](11-platforms-and-packaging.md#discovery) is flagged as a
  problem.
- System copies are never touched.

## Keys

| Key | Signs | Lives | If lost | If leaked |
|---|---|---|---|---|
| Updater key (Tauri) | App update artifacts | Private half and its password as secrets of a protected CI environment that only the release job uses (`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`), plus an offline backup | Existing installs can no longer update in-app; users must download by hand once | Attacker still needs to serve a file from the release URL; rotate by releasing a build with a new public key through the old one |
| Engine manifest key | `manifest.json` | **Only** on the maintainer's machine and an offline backup; never in CI | Switch to the spare key (already in every app) | Sign a manifest with the spare that raises `sequence`; ship an app release that removes the leaked key |
| Spare manifest key | Nothing until needed | Offline only | Generate a new spare in the next app release | As above |

Why the manifest key stays off CI: a manifest decides which shell script runs on every
user's machine. Signing it is a deliberate act after the maintainer's own live check
([G13](17-decisions.md)), not a side effect of a push.

## Procedures

### Releasing the app

1. Version bump and [changelog](#changelog) on `dev`, then merge into `main` (`git merge --no-ff dev`), so
   that `main` has one commit for each version.
2. Tag. CI builds every package, the updater artifacts and `latest.json`, and creates a
   **draft** release with SHA-256 sums.
3. Run the release checklist ([15](15-testing.md#release-checklist)) on the draft's
   files.
4. Publish the release (stable) or mark it pre-release; the job rewrites `beta.json`.
5. Update the AUR packages.

Nothing is published by a push alone.

### Publishing an engine pack (when upstream changes)

1. Read upstream's diff between the last supported commit and the new one. Every line,
   because it will run on users' machines.
2. If the scraping functions, their names, the `# MAIN` marker or the link line format
   changed: write a new bridge folder (`engine/bridges/<provider>-<n>/`). Otherwise reuse
   the bridge.
3. Record new fixtures and run the engine tests
   ([15](15-testing.md#engine-fixtures)).
4. Run the live self-test by hand ([G13](17-decisions.md)).
5. Add the pack to the manifest source, mark the previous one `superseded`, raise
   `sequence`, run `engine/manifest` tooling to compute checksums and write the JSON.
6. Sign with the manifest key. Push the two files to the `engine` branch and the mirror.
7. Watch the issue tracker for a day.

There is no promise about how fast this happens. The escape hatch exists for the gap.

### Revoking a pack

Set its `state` to `revoked`, raise `sequence`, sign, push. Use when a pack is found to
misbehave. Apps disable it at their next check.

### Updating tool pins

When a tool release matters (a security fix, or a yt-dlp change needed for HLS): update
the entries with new URLs and checksums, sign, push. Otherwise review pins every three
months.
