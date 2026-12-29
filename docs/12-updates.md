> **2026-12-28 Local-Library Pivot:** Signed `ani-cli` engine packs, engine manifests and
> the untested-script escape hatch are retired. Only optional GitHub Releases app updates
> remain.

# 12. Updates

Three things update on separate tracks, so that a change in ani-cli's source never needs
an app release ([D11](17-decisions.md)).

| Track | What | How often it changes | Trust | Installs |
|---|---|---|---|---|
| The app | Moonreel itself | Weeks to months | Tauri updater signature | On a click |
| Engine packs | An ani-cli version plus its bridge | Whenever upstream changes; several times in some months | Signed manifest | Automatically (setting) |
| Managed tools | yt-dlp, ffmpeg, curl-impersonate | Rarely | Checksums inside the signed manifest | On a click |

Plus one unsigned path the user must choose: [the escape hatch](#the-escape-hatch).

The repository is <https://github.com/paukot/Moonreel>.

## The app

Moonreel looks for a new version with its own HTTP client, the same way for every install kind.
Only an installation uses Tauri's updater plugin.

**The list.** Each release has a `latest.json`:

```json
{
  "version": "1.2.0",
  "notes": "…",
  "changes": { "version": "1.2.0", "date": "2027-03-01", "intro": [], "sections": [{ "kind": "new", "points": ["…"] }] },
  "pub_date": "2027-03-01T12:00:00Z",
  "platforms": {
    "linux-x86_64":   { "signature": "<.sig contents>", "url": "https://github.com/paukot/Moonreel/releases/download/v1.2.0/Moonreel_1.2.0_amd64.AppImage" }
  }
}
```

**It is not signed**, only the files it names are. So nothing it says is believed further than it
is checked: at most 256 KB, 30 s in all, a version that `semver` reads, and `changes` only when the
page can show it (a real day, the three kinds of section, at most 60 texts of 500 characters).
Changes that do not pass are left out and the version is still offered. No address of the list is
ever opened: the page of a release is put together from the checked version.

**Channels.** GitHub's "latest release" skips pre-releases, so:

| Channel | Address | Used by |
|---|---|---|
| `stable` | `…/releases/latest/download/latest.json` | 1.0 and later, by default |
| `beta` | `https://raw.githubusercontent.com/paukot/Moonreel/release-channels/beta.json` (a file on a branch) | All builds before 1.0; opt-in afterwards (`updates.channel`) |

Both addresses are in `crates/updates/src/app.rs`. Choosing another channel asks its list at once,
also with the automatic check off, and again after an hour until it has answered; during an
installation, once that is over. What was offered in the other channel and the time of its last
check go. A 404 from `stable` is an answer: there is no release yet, only test versions.

**The key.** `plugins.updater.pubkey` in `src-tauri/tauri.conf.json` is the public key that every
new version has to be signed with, as `tauri signer generate` writes it. While it is empty, a build
looks for no new version: it asks nobody, shows no banner, and About says so. With
`MOONREEL_PUBLISH=1` a build without the key fails.

**Behaviour**

1. Check 30 s after start and then every 24 h by the wall clock while open, if
   `updates.app_auto_check` is on. A check that failed is made again an hour later and shows
   nothing. "Check now" in Settings → About always works. About says "Moonreel is up to date" only
   after an answer of this channel in this run, and otherwise only when it last asked. Nobody is
   asked before the notice of the first run is accepted. It also works with data that can only be
   read, such as that of a newer Moonreel. Without any data nobody is asked, and About says that.
2. A newer version raises the banner "Moonreel 1.2.0 is available" with
   [Install and restart] and "What's new in 1.2.0". The latter opens a dialog with the
   release notes and the buttons [Later], [Skip this version] and [Install and restart]; it is
   left out when the list has no notes that can be shown. "Later" and a dismissal hold until the
   next start or a newer version. A skipped version is offered on About only. The same banner
   shows the download, with [Cancel], and why an installation failed. That reason stays until the
   user asks for new versions or a check finds another one.
3. An installation never begins without a click. When a download runs or something plays, the
   page asks first: both stop, and the downloads go on after the restart. They are not paused,
   because a pause is stored and would hold them after the restart too. The restart stops only
   what the user has agreed to. When something of another kind began during the download, the new
   version is put in its place all the same, and the banner and About say "Moonreel 1.2.0 is
   installed and runs from the next start on." with [Restart now], which asks in the same way.
   Until then no other version is looked for or offered, and a Quit just ends the app.
4. Copies that cannot replace themselves ([11](11-platforms-and-packaging.md#install-kinds)) get
   the same banner with [Open download page], and so does the dialog. A `system` copy is told to
   update it the way it was installed. No command is named: Moonreel cannot tell a `.deb` from the
   AUR or a source build, and none of the package managers has a repository of Moonreel's.
5. Downgrades are never offered.
6. The data schema may migrate on first start of the new version
   ([07](07-data-and-storage.md#migrations)); a backup is taken first.

**Installing an AppImage.** Whatever is not certain ends it, and the old version stays.

1. Before anything is fetched: the file may be replaced, and it is the one that runs. The variable
   `APPIMAGE` alone does not prove that, because every program that an AppImage starts inherits it.
   So the system has to say that `$APPDIR` is a FUSE mount named after that file, and the file has to
   be the same one (device and inode) as at the start. An image that was unpacked to run, for want
   of FUSE, is not mounted and only announces. A file that may not be replaced is a failed
   installation with its reason and [Open download page].
2. Tauri's updater plugin gets the list that the check has read (`restore_update`), so it asks for
   none itself. The address of the file has to be on the allow-list, and so has every redirect.
   The file is kept in memory, at most 512 MB.
3. It has to be signed with the key of this build **for just this version**: the version stands in
   the signed comment of the signature. The list is not signed, and could otherwise offer an old
   genuine file as a new version. `tauri signer sign` writes the version only with
   `--app-version`; a signature without one is refused.
4. The new file has to be an AppImage. It is written beside the old one and takes its place in one
   step, with the same permissions; a symbolic link stays one. An interruption at any time leaves a
   program that starts. Until it is whole the new file has a fixed name,
   `.<name of the AppImage>.moonreel-new`: what an interruption left there is removed at the next start
   and before the next write, and no other file of the folder is touched. When a second Moonreel has
   taken that name meanwhile, nothing is put in place: only the file that was written may be. The plugin's own installation is not used: it moves the old file away
   first, and runs a package manager as root for a `.deb` or `.rpm`.
5. Moonreel ends the ordinary way and starts again ([03](03-architecture.md#process-and-threading-model)),
   unless that has to wait (3 above). A Quit during step 4 lets the file be written and is not
   followed by a start: the user wants the app gone.

Until step 4 it can be cancelled.

**Release notes** shown in the app come from the `changes` field, which is the version's entry in
the changelog as `scripts/changelog.mjs` reads it, in English. Translated notes are out of scope
for 1.0. `notes` has the same as plain text, for others who read the format.

### Changelog

[CHANGELOG.md](../CHANGELOG.md) is the one place where changes are written down for users
([G53](17-decisions.md)). It is built into the app and shown under Settings → About →
"What's new", so it works offline and never names a version that is not installed.

- Every merge into `main` has an entry, newest first. Its heading is the date until the first
  tagged release, and the version with its date from then on: `## 0.1.0 (2027-03-01)`.
- An entry is an optional sentence or two, then short points under `### New`, `### Improved` and
  `### Fixed`, about ten in all. Only what a user notices is listed. Headings, paragraphs and
  points are all the file uses, so no Markdown renderer is needed: `scripts/changelog.mjs` turns
  it into data at build time and fails, with the number of the line, on anything else. It refuses
  links, HTML, emphasis, code, tables, numbered and nested lists, other headings, a section
  without a point, an entry without text and entries out of order. A point goes on in lines
  indented by two spaces. Text under the title, before the first entry, is not shown.
- The page shows the newest entry open and the older ones folded.
- At about 1 KB for each version the file stays small. If it ever reaches 200 KB, the entries
  of old major versions move to a file of their own that is not built in.
- The rules of [13](13-legal-and-distribution.md#the-projects-public-face) hold for it.

## Engine packs

### The manifest

One static file, `engine-manifest.signed`: the signature as minisign writes it, an empty line, then
the JSON. They are one file because a cache on the way keeps two files apart for minutes, and a
new list with an old signature looks like an attack ([G60](17-decisions.md)).

Locations (compiled into the app):

1. `https://raw.githubusercontent.com/paukot/Moonreel/engine/engine-manifest.signed` (branch
   `engine` of the main repository).
2. A mirror on a second host (optional; see the takedown plan in
   [13](13-legal-and-distribution.md#if-the-repository-is-taken-down)).

Because the file is signed, a mirror does not need to be trusted. The regular check stops at the
first place that gives a valid list. A check that the user asks for asks every place and takes the
newest, so that one place that stands still cannot hide a newer list from somebody who looks.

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
      { "version": "2026.12.12", "os": "linux", "arch": "x86_64",
        "urls": ["https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_linux.zip"],
        "sha256": "<hex>", "size": 18000000, "archive": "zip", "unpacked_size": 40000000,
        "bin": [{ "name": "yt-dlp", "path": "yt-dlp_linux" }] }
    ],
    "ffmpeg": [
      { "version": "9.1-20261130", "os": "linux", "arch": "x86_64",
        "urls": ["https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/<tag>/<file>.tar.xz"],
        "sha256": "<hex>", "size": 54834744, "archive": "tar.xz",
        "keep": ["<top>/bin/ffmpeg", "<top>/bin/ffprobe", "<top>/lib/lib", "<top>/LICENSE.txt"],
        "unpacked_size": 206937363,
        "bin": [{ "name": "ffmpeg", "path": "<top>/bin/ffmpeg" },
                { "name": "ffprobe", "path": "<top>/bin/ffprobe" }] }
    ]
  },
  "upstream": {
    "untested_url": "https://raw.githubusercontent.com/pystardust/ani-cli/master/ani-cli"
  },
  "messages": [
    { "id": "2026-12-source-outage", "level": "warning",
      "min_app_version": null, "max_app_version": null,
      "text": { "en": "The source site is having problems. Nothing needs to be done." },
      "until": "2026-12-28T00:00:00Z" }
  ]
}
```

| Field | Rule |
|---|---|
| `schema` | The app ignores a manifest with a schema number it does not know (and keeps the last good one). |
| `sequence` | Goes up by one with each list. A lower one than the stored list has is refused (`updates.manifest_rollback`), the same one changes nothing. At most 2^53 − 1. For the spare key see [Verification](#verification). |
| `packs[].id` and every other name that becomes a folder | `[a-z0-9][a-z0-9._-]{0,63}` without `..`, a dot at the end or the name of a Windows device. An ID with `untested-` is refused. |
| `packs[].released_at` | Decides which of two packs is newer. Versions are not compared. |
| `packs[].state` | `current`, `superseded` (kept installable for pinning), `revoked` (must not run; an installed copy is disabled). `revoked` counts even when the rest of the entry cannot be read. |
| `packs[].min_app_version`, `max_app_version` | A pack outside the running app's range is not installed; if it is the newest, the app says an app update is needed. |
| `packs[].ani_cli.urls` | Upstream's own repository at a fixed commit ([G12](17-decisions.md)). The checksum pins the bytes. |
| `packs[].bridge` | The first address is this repository at a commit, the others are mirrors. Absent for a pack that should run in fallback mode only. |
| `packs[].mode_scope` | `links` or `all`: whether sub/dub changes search results and episode lists for this provider ([04](04-engine-ani-cli.md#the-engine-pack)). Copied into `pack.json`. |
| `tools` | See [11](11-platforms-and-packaging.md#managed-installs). One entry for each tool, `os` and `arch`, named as Rust names them. The builder takes `linux` and `x86_64` only; the app passes over an entry for anything else. `archive` is `none`, `zip`, `tar.gz` or `tar.xz`. `7z` is kept for later: the app leaves such an entry out, and the builder refuses it. `version` is also a folder name. |
| `tools[].bin` | The programs in it: the name each is known by and its path. Paths are relative, with `/` and without `..`. |
| `tools[].keep` | Beginnings of paths in the archive. Only what begins with one of them is written. Absent: everything. |
| `tools[].unpacked_size` | Exactly the bytes that are written: the limit while unpacking, and what has to be free on the disk. Needed for every archive. |
| `upstream.untested_url` | Where the escape hatch fetches from. The same URL is compiled into the app and used when no manifest can be read. Only `https://raw.githubusercontent.com/pystardust/ani-cli/` URLs are accepted; another one counts as none. |
| `messages` | Short notices from the project, shown as a banner. Text only, no markup, no links. `level` is `info` or `warning`. At most 300 characters, and English is always there. Used for "the source is down, do nothing" so users stop reinstalling, which is why a `warning` goes before the engine's own banner ([G64](17-decisions.md)). A dismissed one comes back with the next start, until `until`. |

Unknown fields are ignored, so fields can be added without a schema bump. An entry that this app
cannot read, such as one with an archive type it does not know, is left out with a log line, and
the rest of the list counts.

The list is made and checked by `engine/manifest/build.mjs` from `engine/manifest/manifest.source.json`
([how](../engine/manifest/README.md)). It refuses what the app would only leave out.

### Verification

- Signature scheme: minisign with Ed25519 over a BLAKE2b hash, verified in Rust with a pure-Rust
  verifier. The tool now makes keys of another kind unless it is told `-E`, and signatures of
  an old kind when it is told `-l`. The app takes neither.
- The app carries **two** public keys: the current one and a spare. Either may sign.
- **The spare key retires the current one** ([G62](17-decisions.md)). It signs only once the current key is lost or
  stolen. An app takes the first list by the spare key whatever `sequence` the current key has
  used, since a thief could have used up the numbers. From then on that installation takes no
  list by the current key any more.
- Order of checks: download (at most 1 MB) → signature over the exact bytes → parse → `schema` and
  `sequence` → accept and store as one row of the database, as it was signed
  ([07](07-data-and-storage.md)). At every start its signature and its format are checked again,
  but not its number: that is a rule for a list that is fetched, and a build with a higher
  `min-sequence` keeps what the installation has accepted.
- After a change of keys, a stored list signed by a key that the new build does not carry no longer
  counts. Until the next check gets a list, the app has none: the bundled pack runs, and a
  pinned signed pack waits.
- A list that fails any check is discarded; the stored one stays in use.
- A fresh installation has no stored list. `engine/manifest/min-sequence` is compiled in, and a list with
  a lower number is refused from the beginning.
- Every file fetched because of the manifest is checked against its size and SHA-256 while it is
  written, and packs again after they are moved into place and before each use.
- **A build without keys** trusts no list and asks for none: no request leaves it. This is so while
  `engine/manifest/keys/` holds placeholders. With `MOONREEL_PUBLISH=1`, which a release build has to
  set, such a build fails, and so does every build with only one of the two keys ([G63](17-decisions.md)).

**What this does not protect against**

- Whoever holds every location can go on serving the same genuine list. The app cannot tell this
  from a project that has nothing new. The list has no expiry date, since it is signed by hand
  and would run out whenever the maintainer is away.
- A program that runs as the same user can change the database, the environment or the shell.
  The checksums before each use catch damage and careless edits, not that.
- The maintainer signing something bad.
- A computer that is offline goes on using a withdrawn pack until its next check.

### Checking and installing

| Trigger | Fetches the list | May install | May ask the source |
|---|---|---|---|
| Start, once the window is up and the [first-run notice](02-screens-and-flows.md#first-run-setup) is accepted | yes | yes | **no** |
| Every `engine.manifest_interval_h` hours | yes | yes | **no** |
| The source has answered [something the user started](#the-test-of-a-new-pack) | no | no | one test |
| The health banner comes up | no | no | no, but the choice between the installed packs is made again |
| `engine.auto_update` is turned on or off, or the first-run setup is finished | no | yes | **no** |
| "Check now", the banner's button, "Install", or a pin taken away | yes, every location | yes | one test |

The timer never reaches the source ([G40](17-decisions.md), [G61](17-decisions.md)): a test needs a value that only the user's own act
makes. The two rows that install nothing make sure that an installation that fails is not repeated
behind each use of the source. Offline, a check on the timer is quiet; one the user asked for reports
`updates.manifest_unreachable`.

Installing a pack: download script and bridge to a temporary folder, trying the addresses in
order, verify both checksums, write `pack.json` ([04](04-engine-ani-cli.md#the-engine-pack)), move the folder into place and check it
again there. One pack is installed and one is tested in each run.

Until the first-run setup is finished no pack installs by itself, as with `engine.auto_update` off:
nothing is downloaded there without a click ([02](02-screens-and-flows.md#first-run-setup)). The list
is still fetched.

With `engine.auto_update` off, a new pack is only offered, and the user installs it. "Install"
takes the candidate and nothing else (`updates.pack_not_newest`): an older pack is not needed and
would be deleted again at once. "Use" installs an older one and pins it. "Install" also takes a pin
on another pack away, since it is the user's later word, but only when the pack is in place: after a
download that failed the pin is still there.

### Choosing a pack

The candidate is the newest pack by `released_at` whose state is `current` and whose app-version
range includes this app. The state counts, not the date alone: when a newer pack is set back to
`superseded`, the older `current` one is the candidate.

One rule decides after every step; the first row that fits counts.

| Situation | What happens |
|---|---|
| The pinned pack is revoked, out of range or no longer listed | The pin is removed, the user is told, and the rows below decide |
| The pinned pack may run | It is used. Nothing else is installed or tested |
| The pinned pack is missing or damaged | Another one runs meanwhile. It is installed again, also with automatic updates off; without any list the pin waits for one |
| The active pack is revoked, damaged, unlisted or out of range | The best installed pack takes over at once, without a test and also with automatic updates off: one that did not fail its test, then `current`, then the newest |
| Nothing that may run is installed | The active pack is stopped first; a play or a download that is already running goes on. Then the candidate is installed and used without a test, by the next check or a click. With automatic updates off it is offered, also when it was offered before. Once another pack runs, the user is told that this one was withdrawn. Without a candidate, the engine reports `engine.pack_revoked` or `engine.no_pack` |
| The active pack is the candidate | Nothing |
| The candidate is not installed | It is installed, or offered with automatic updates off |
| It passed its test | It becomes active. Toast "Engine updated". The health banner goes only if that test has just run |
| It failed, and the active pack works | The active pack stays. The test is repeated only on a click |
| It failed or was not tested, and the active pack does not work | It becomes active, since nothing is lost. The health banner stays. Behind a click it is tested first |
| It was not tested, and the active pack works | It waits for [its test](#the-test-of-a-new-pack) |

- The bundled pack takes part with the `released_at` of `bundled.json`, also without a list. An entry with its
  ID and other checksums is ignored, but `revoked` counts.
- A newer `current` pack that needs a newer app is reported (`updates.pack_needs_newer_app`), and the
  newest one that fits is still the candidate.
- Revoking a pack also blocks its script in an untested pack, unless a pack of the list that is not
  revoked uses the same one: then it was the bridge that was bad.
- When a pack of another provider becomes active because of its test or because the old one does not
  work, the stored source addresses of other providers are dropped, except where one holds
  the only title of a show. When a pack only stands in for an unusable one they stay, so
  that a brief fault does not cost the user their "Wrong show?" choices.
- After a change, signed packs are deleted that are not active, pinned, the candidate, the one before or
  the one that would take over.
- "Use" on the engine page installs a pack if needed, pins it and makes it active without a test: it is the user's word.
  The active, the pinned and the bundled pack and the candidate cannot be removed.

### The test of a new pack

The self-test of [04](04-engine-ani-cli.md#health) with the new pack, while the active one stays in use. It asks the
source, so it runs only behind something the user did: a click, or the next time the source
has answered them.

What counts is that the user started this very operation. Each caller of the engine says so, and one
that says nothing does not count.

| Counts as the user | Does not count |
|---|---|
| A search | The download queue, with its retries |
| Opening an episode list on the show page or in the download dialog, and its refresh | Asking for the list again after a play whose episode was not there |
| A play, and going to another episode, also during the countdown | The next episode when the countdown ends, and the list a play asks for to know it |
| Another quality during a play | Links asked for again after a stream has failed |
| A self-test that the user starts: "Test now", and the check of the first-run setup | Finding out which show a result is |

An answer that only says that the source is down or has had enough (HTTP 5xx, 408, 429) starts no test.

- It waits behind the user's own calls, under the same limits, and uses no cache and no stored address.
- Its steps are kept under the new pack's own ID and do not count for the health banner.
- A bridge that does not fit the script is tried once more in fallback mode.
- **Passed**: every step gave something. **Failed**: a step shows that the pack is at fault: the source
  answered and the pack found nothing in it, or it refused the pack's request (HTTP 404, 410 and the
  others that are not named next). **Unclear**: anything that says nothing about the pack, such as no
  network, or a source that is down or has had enough (HTTP 5xx, 408, 429). An unclear test is
  repeated on a click, or behind the user's next use of the source after an hour.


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

`bundled.json` is one pack in the shape of a [manifest](#the-manifest) entry, without
`max_app_version`, `state` and `notes`. The list has the same pack with the same values, which
`node engine/manifest/build.mjs --check` compares. Its bridge comes from the repository, so `bridge` has a `path` from the root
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
  "released_at": "2026-12-26T00:00:00Z",
  "min_app_version": "0.1.0",
  "selftest_title": "one piece"
}
```

`npm run engine:fetch` downloads the script, compares size and SHA-256 of both files and
writes the pack folder to `engine/bundled/<id>/`, which Git ignores. `crates/engine` compiles
the same file in as the build-time list that a `bundled` pack is checked against. With
`--ani-cli <file>` it takes that file or fails, and reaches nothing: for a package whose build
fetches its own sources, such as the AUR's ([11](11-platforms-and-packaging.md#linux-packages)).

## The escape hatch

For when playback is broken, no signed pack fixes it, and nothing new has been published
yet ([D11](17-decisions.md), F-ENG-3). A user can also want the newest ani-cli without a
problem: it is tested before it is used, and one that does not pass changes nothing.

**When the button is offered.** Always on Settings → Engine, under "Newest ani-cli", also
while the engine works. In the health banner only when a manifest check within the last hour
found nothing newer than the active pack.

**What happens**

1. A dialog explains, and only [Download and check] proceeds:

   > **Try the newest ani-cli?**
   > Moonreel normally runs a version of ani-cli that its maintainer has checked. This
   > downloads the newest version straight from ani-cli's authors and runs it on your
   > computer **before anyone has checked it for Moonreel**. It is the same script that
   > terminal users get from `ani-cli -U`. It may fix playback, or it may not work with
   > Moonreel at all.

2. Fetch `untested_url` over HTTPS (limit 300 KB, 20 s). The address that answers after
   redirects must be a file of the same repository too: other people's repositories are on
   the same host. The script is held in memory. Nothing is written yet, so nothing is left of
   it when the app ends, and no other program can change what the user is shown.
3. Sanity checks; any failure stops with `updates.untested_rejected`:
   - the first line is exactly `#!/bin/sh`;
   - exactly one line is `version_number="<digits and dots>"`;
   - is valid UTF-8 with no NUL bytes, and ends with a line break.
4. If the list has withdrawn its SHA-256, stop with `updates.untested_withdrawn`. If an
   installed pack has the same script, say so and stop. If the newest signed pack has it, offer
   that one: it is the same script, checked and with a bridge.
5. Show what was fetched: version, SHA-256, size, a link to upstream's commit history,
   and [Use this version] / [Discard].
6. On confirmation: write a pack with id `untested-<first 12 hex>`, origin `untested`, no
   bridge, and then its row in `engine_packs`. That row, with the SHA-256 shown in step 5, is the
   record of the user's acceptance: the engine runs an untested script only when its checksum
   is in such a row, whatever the `pack.json` beside it says. Nothing but this confirmation
   writes it, and at the start a folder without a row is deleted. Its provider is its own ID:
   nobody knows which one the script uses, and an address of another one could lead to the
   wrong show. Run the self-test in fallback mode, beside the active pack.
7. The test ends in one of three ways:

   | Result | What follows |
   |---|---|
   | Passes | The pack becomes active. A pin is taken away: this is the later word of the user |
   | Fails | It stays installed but inactive, so that the page can say so later. The dialog says that the newest script did not work either and that nothing was changed |
   | Unclear, such as without a connection | The same, but it says that the script could not be tested, and offers the test again |

   Only one untested pack is kept beside the active one. The test finds the links of one show
   and no more, and the dialog says so.

The checks of step 3 find accidents, such as an error page. They cannot find a script that does
harm: it runs with the rights of the user, as `ani-cli` in a terminal does.

**While an untested pack is active**

- A persistent "Untested engine" chip in the top bar links to the engine page.
- The engine runs in fallback mode only (no bridge is ever paired with an unreviewed
  script).
- A signed pack replaces it automatically, even if `engine.auto_update` is off, when it has the
  same script or was released after the packs that were listed when the user accepted the
  untested one, by [Use this version] or later by [Test again]. The untested pack is deleted, and a toast says so.
- [Remove untested engine] on the engine page goes back to the best checked pack that is
  installed. It needs no connection: the pack that was active before is kept for this.
- A script that the list withdraws is left at once, like a withdrawn pack.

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
| Updater key (Tauri) | App update artifacts | Private half and its password as secrets of the protected CI environment `release` (`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`), which only the job `sign` uses: it builds nothing. Plus an offline backup | Existing installs can no longer update in-app; users must download by hand once | Attacker still needs to serve a file from the release URL; rotate by releasing a build with a new public key through the old one |
| Engine manifest key | `engine-manifest.signed` | **Only** offline with the maintainer, and in a backup; never in CI | Sign with the spare key, which is in every app | Sign a list with the spare key, which ends the leaked one wherever that list arrives; ship an app release in which the spare key is the current one, beside a new spare |
| Spare manifest key | Nothing until needed | Offline only, apart from the other | Put a new spare into the next app release | The same, soon: a list signed with it would end the current key |

The spare key becomes the *current* one after it was used, and is not replaced by a new pair: there is one
published file with one signature, and this way versions from before and after the change can
both check it. The commands are in [the builder's README](../engine/manifest/README.md).

Why the manifest key stays off CI: a manifest decides which shell script runs on every
user's machine. Signing it is a deliberate act after the maintainer's own live check
([G13](17-decisions.md)), not a side effect of a push.

## Procedures

### Releasing the app

A version is `x.y.z`, with no suffix. Before 1.0 the release is marked as a pre-release, which is
what tells a test version from a stable one. A number like `1.0.0-beta.1` is refused by the scripts:
Debian takes it for newer than `1.0.0`, and Arch does not allow it. How a beta after 1.0 is
numbered is decided when there is one.

1. On `dev`: head the newest entry of the [changelog](#changelog) with the version and its date, write the
   `sequence` of the published engine manifest into `engine/manifest/min-sequence`, and commit. Then
   `node scripts/release.mjs prepare <version>` writes the version into `Cargo.toml`, `Cargo.lock` and
   the PKGBUILDs. Commit that too. `node scripts/release.mjs check` says what is still missing.
2. Merge into `main` (`git merge --no-ff dev`), so that `main` has one commit for each version, and push.
   (Alternatively, push a `v<version>` tag on a commit already on `main`.) `.github/workflows/release.yml` then

   | Job | Does | Rights |
   |---|---|---|
   | `check` | Runs `scripts/release.mjs check`, resolves `v<version>`, and skips cleanly if that release already exists on a `main` push | Read |
   | `build` | `packaging/build-linux.sh` with `MOONREEL_PUBLISH=1`, building `.AppImage`, `.tar.gz`, `.deb`, `.rpm`, `SHA256SUMS` and `THIRD-PARTY-SOURCES.md` | Read, no secrets |
   | `sign` | Runs only when `plugins.updater.pubkey` is set. Waits for approval, signs the AppImage for this version, and hands on the signature only | Read; the updater key in one step |
   | `publish` | Checks the sums (and signature when signed), writes `latest.json` when signed, creates `v<version>` if needed, and publishes the GitHub Release (`--prerelease` for `v0.*`) with all files | Write, no key |

   The packages stay byte for byte the ones that were checked in the build image. A release that is
   already published is never overwritten: bump the version for the next release.
4. Run the release checklist ([15](15-testing.md#release-checklist)) on the draft's files. An update
   from inside the app can only be tried once the release is published: the last part of the list.
5. Publish the release. The job `channel` then puts its `latest.json` in the place of `beta.json` on
   the branch `release-channels`, but only when its version is higher: a fix of an old version must not
   take a newer one away from those who test.
6. Update the AUR packages: `node scripts/release.mjs aur <version>` prints the checksums of the
   published files.

Tags and published releases wait in two queues, each in its order: a tag without an approval holds
up no channel. Nothing is published by a push alone. The files of a published release and its tag never change
again, so the workflow works with GitHub's immutable releases as well as without. A faulty
release gets a new version.

**Once, before the first release:**

1. `npx tauri signer generate -w <offline folder>/moonreel-updater.key`, with a password. Two offline
   copies, each read back once. The content of the `.pub` file goes into `plugins.updater.pubkey` in
   `src-tauri/tauri.conf.json`.
2. An environment `release` in the settings of the repository: a required reviewer (one person who
   releases alone needs "Prevent self-review" off), deployment from tags `v*` only, and the two
   secrets `TAURI_SIGNING_PRIVATE_KEY` (the text of the key file) and
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Neither is a secret of the repository, where every
   workflow could read it.
3. A ruleset by which only the maintainer creates, moves or deletes tags `v*`: the workflow that runs is
   the one in the tagged commit. A ruleset of `main` that requires checks names the jobs of
   `.github/workflows/ci.yml`: `lint`, `generated`, `supply-chain`, `rust` and `frontend`. Until 2026-12-27
   `rust` ran once per system, as `rust (ubuntu-24.04)` and so on: those names never report again.
4. The branch `release-channels` with any one file. The job makes `beta.json` in it.
5. The two manifest keys ([the builder's README](../engine/manifest/README.md)).

### Publishing an engine pack (when upstream changes)

1. Read upstream's diff between the last supported commit and the new one. Every line,
   because it will run on users' machines.
2. If the scraping functions, their names, the `# MAIN` marker or the link line format
   changed: write a new bridge folder (`engine/bridges/<provider>-<n>/`). Otherwise reuse
   the bridge.
3. Record new fixtures and run the engine tests
   ([15](15-testing.md#engine-fixtures)).
4. Run the live self-test by hand ([G13](17-decisions.md)).
5. Push the bridge: the list names its commit.
6. Add the pack to `engine/manifest/manifest.source.json`, mark the previous one `superseded`, and take
   the checksums from the script that was read, never from a new download. Build the list
   with `engine/manifest/build.mjs` and read what changed.
7. Sign with the manifest key, join the signature and the list, and push the one file to the `engine`
   branch and the mirror. Each command is in [the README](../engine/manifest/README.md).
8. Watch the issue tracker for a day.

There is no promise about how fast this happens. The escape hatch exists for the gap.

### Revoking a pack

Set its `state` to `revoked` and publish as above from step 6. Use when a pack is found to misbehave.
Apps disable it at their next check. The entry stays in the list for good: without it an app only
stops using the pack, and neither tells the user why nor blocks its script.

### Updating tool pins

When a tool release matters (a security fix, or a yt-dlp change needed for HLS): update
the entries with new URLs and checksums, sign, push. Otherwise review pins every three
months. How is in [the builder's README](../engine/manifest/README.md).

A pinned release is at least 14 days old, except for a security fix
([G65](17-decisions.md)). The builder refuses addresses with `latest` in them. The
project of the ffmpeg builds deletes each one after two weeks, except the last of a month. So
the builder refuses

- a build of a month that is not over, as nobody knows yet whether it is the last. For a security
  fix `--short-lived` lets it pass for its two weeks and prints when it is deleted. Before that
  day a list with another build has to be published: a newer one of the same month, again with
  the option, or the last one once the month is over;
- a build of a month that is over, unless it is from the last three days of that month. Whether
  a later one followed within them cannot be seen from the address: the maintainer looks.

A short-lived pin whose two weeks or whose month is over is refused by `--build`, with the option
too. `--check --short-lived`, which CI runs, only warns of it: a date must not turn a change red
that has nothing to do with it. The rule protects where a list is made, as with a withdrawal
that leaves no current pack.
