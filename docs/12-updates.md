# 12. Updates

Moonreel updates one thing: itself, from its releases on GitHub ([D11](17-decisions.md)). It
installs and updates no other program ([G73](17-decisions.md)).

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
page can show it (a real day, the three kinds of section, at most 60 texts of 500 characters,
no control characters). The version is at most 40 characters long.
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
looks for no new version: it asks nobody, shows no banner, and Settings → Updates says so. **It is
empty in the repository today**, so no build of it looks for one, and a release is made without a
signature and without a `latest.json` ([Keys](#keys)). A key that is there and is not one fails
the build.

**Behaviour**

1. Check 30 s after start and then every 24 h by the wall clock while open, if
   `updates.app_auto_check` is on. A check that failed is made again an hour later and shows
   nothing. "Check now" in Settings → Updates always works. The page says "Moonreel is up to date"
   only after an answer of this channel in this run, and otherwise only when it last asked. The
   checks by themselves begin only once the notice of the first run is accepted. It also works
   with data that can only be read, such as that of a newer Moonreel. Without any data nobody is
   asked, and the page says that.
2. A newer version raises the banner "Moonreel 1.2.0 is available" with
   [Install and restart] and "What's new in 1.2.0". The latter opens a dialog with the
   release notes and the buttons [Later], [Skip this version] and [Install and restart]; it is
   left out when the list has no notes that can be shown. "Later" and a dismissal hold until the
   next start or a newer version. A skipped version is offered in the settings only. The same banner
   shows the download, with [Cancel], and why an installation failed. That reason stays until the
   user asks for new versions or a check finds another one.
3. An installation never begins without a click. While something plays that the end of the app
   would cut off, the page asks first (`updates.app_busy`): an episode that is being opened, or
   one in a player that Moonreel controls. A player that was only started goes on and is not
   asked about. The restart stops only what the user has agreed to. When playback began during
   the download, the new version is put in its place all the same, and the banner and the
   settings say "Moonreel 1.2.0 is installed and runs from the next start on." with
   [Restart now], which asks in the same way. Until then no other version is looked for or
   offered, and a Quit just ends the app.
4. Copies that cannot replace themselves ([11](11-platforms-and-packaging.md#install-kinds)) get
   the same banner with [Open download page], and so does the dialog. A `system` copy is told to
   update it the way it was installed. No command is named: Moonreel cannot tell a `.deb` from the
   AUR or a source build, and none of the package managers has a repository of Moonreel's.
   Running `install.sh` again is another way to the newest release
   ([11](11-platforms-and-packaging.md#linux-packages)); the app knows nothing of it.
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
([G53](17-decisions.md)). It is built into the app and shown under Settings → Updates, and behind
"What's new" in Settings → About, so it works offline and never names a version that is not
installed.

- Entries stand newest first. A release is headed by its version and date,
  `## 0.1.0 (2026-12-28)`. What is not released yet stands in an entry headed by a date alone,
  `## 2026-12-30`, which gets its version when the release is prepared. No other heading is
  read: one such as "Unreleased" fails the build.
- An entry is an optional sentence or two, then short points under `### New`, `### Improved` and
  `### Fixed`, about ten in all. Only what a user notices is listed. Headings, paragraphs and
  points are all the file uses, so no Markdown renderer is needed: `scripts/changelog.mjs` turns
  it into data at build time and fails, with the number of the line, on anything else. It refuses
  links, HTML, emphasis, code, tables, numbered and nested lists, other headings, a section
  without a point, an entry without text and entries out of order. A point goes on in lines
  indented by two spaces. Text under the title, before the first entry, is not shown.
- The first sentence of a point says what changed, in few words: it stands on a line of its own,
  above the rest.
- The page shows the newest entry open and the older ones folded.
- At about 1 KB for each version the file stays small. If it ever reaches 200 KB, the entries
  of old major versions move to a file of their own that is not built in.
- The rules of [13](13-legal-and-distribution.md#the-projects-public-face) hold for it.

## Keys

| Key | Signs | Lives | If lost | If leaked |
|---|---|---|---|---|
| Updater key (Tauri) | The AppImage of a release | Private half and its password as secrets of the protected CI environment `release` (`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`), which only the job `sign` uses: it builds nothing. Plus an offline backup | Existing installs can no longer update in-app; users must download by hand once | Attacker still needs to serve a file from the release URL; rotate by releasing a build with a new public key through the old one |

It is the only key. No key is set today: `plugins.updater.pubkey` is empty. Until one is,
the job `sign` is passed over, a release has no signature and no `latest.json`, and the
channel is not moved. The packages can still be checked against `SHA256SUMS`, which says
that a file is the one of the release and not who made it.

## Procedures

### Releasing the app

A version is `x.y.z`, with no suffix. Before 1.0 the release is marked as a pre-release, which is
what tells a test version from a stable one. A number like `1.0.0-beta.1` is refused by the scripts:
Debian takes it for newer than `1.0.0`, and Arch does not allow it. How a beta after 1.0 is
numbered is decided when there is one.

1. On `dev`: head the newest entry of the [changelog](#changelog) with the version and its date,
   and commit. Then `node scripts/release.mjs prepare <version>` writes the version into
   `Cargo.toml`, `Cargo.lock` and the PKGBUILDs. Commit that too.
   `node scripts/release.mjs check` says what is still missing.
2. Run the release checklist ([15](15-testing.md#release-checklist)) on the packages that
   `packaging/build-linux.sh` makes of that commit. There is no draft to try afterwards: the
   workflow publishes at once.
3. Merge into `main` (`git merge --no-ff dev`), so that `main` has one commit for each version, and
   push. (Or push a tag `v<version>` on a commit that is on `main`.) `.github/workflows/release.yml` then

   | Job | Does | Rights |
   |---|---|---|
   | `check` | Runs `scripts/release.mjs check` and finds `v<version>`. When that release is there already, a push to `main` ends here without an error, and a tag fails | Read |
   | `build` | `packaging/build-linux.sh` with `MOONREEL_PUBLISH=1`: the AppImage, the `.tar.gz`, the `.deb`, the `.rpm`, `SHA256SUMS` and `THIRD-PARTY-SOURCES.md` | Read, no secrets |
   | `sign` | Only when `plugins.updater.pubkey` is set. Runs in the environment `release`, signs the AppImage for this version, and hands on the signature only | Read; the updater key in one step |
   | `publish` | Checks the sums (and the signature when there is one), writes `latest.json` when signed, and creates the release with all files, as a pre-release for `v0.*`. It is public from then on | Write, no key |

   A release or a tag that exists is never overwritten: a faulty release gets a new version.
4. An update from inside the app can only be tried now: the last part of the checklist.
5. The job `channel` runs when a release is published. It puts the release's `latest.json` in
   the place of `beta.json` on the branch `release-channels`, but only when its version is
   higher: a fix of an old version must not take a newer one away from those who test. A
   release without `latest.json` is passed over. Whether a release that the workflow made
   with its own token starts this job has not been seen: GitHub starts no workflow for what
   that token does.
6. Update the AUR packages: `node scripts/release.mjs aur <version>` prints the checksums of the
   published files.

Runs that a push started (to `main` or of a tag), runs for a published release and runs
started by hand wait in three queues, each in its order.

**Once, before the first signed release:**

1. `npx tauri signer generate -w <offline folder>/moonreel-updater.key`, with a password. Two offline
   copies, each read back once. The content of the `.pub` file goes into `plugins.updater.pubkey` in
   `src-tauri/tauri.conf.json`.
2. An environment `release` in the settings of the repository: a required reviewer (one person who
   releases alone needs "Prevent self-review" off), and the two secrets
   `TAURI_SIGNING_PRIVATE_KEY` (the text of the key file) and
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Neither is a secret of the repository, where every
   workflow could read it.
3. A ruleset by which only the maintainer creates, moves or deletes tags `v*`: the workflow that runs is
   the one in the tagged commit. A ruleset of `main` that requires checks names jobs of
   `.github/workflows/ci.yml` ([15](15-testing.md#ci)).
4. The branch `release-channels` with any one file. The job makes `beta.json` in it.

These settings are the repository's and cannot be read from its files.
