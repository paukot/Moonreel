# The engine manifest

The signed list that tells the app which engine packs exist, which of them must not run any
more and where the managed tools come from. What its fields mean and what the app does with
it is in [docs/12](../../docs/12-updates.md#the-manifest). This page is how a list is made.

Only the maintainer signs and publishes a list. Nothing here asks for a secret key, and no
other script, CI job or agent may.

| File                   | What it is                                                                             |
| ---------------------- | -------------------------------------------------------------------------------------- |
| `manifest.source.json` | The list without `schema`, `sequence` and `generated_at`. Edited by hand               |
| `bundled.json`         | The pack inside the app. The list has the same pack, with the same values              |
| `keys/`                | The public halves of the two keys, compiled into the app                               |
| `min-sequence`         | The lowest `sequence` the app takes, compiled into the app                             |
| `build.mjs`            | Checks the source, builds the list, checks its signature. Its rules are in `rules.mjs` |
| `out/`                 | What `build.mjs` writes. Ignored by Git and emptied by every `--build`                 |

## Once: the keys

[minisign](https://jedisct1.github.io/minisign/) makes two pairs. The **current** key signs
every list. The **spare** key stays unused until the current one is lost or stolen.

1. Make the current pair, with a password. `<offline>` is a folder on a medium that is not
   connected otherwise:

   ```bash
   minisign -G -E -p <offline>/moonreel-manifest.pub -s <offline>/moonreel-manifest.key
   cp <offline>/moonreel-manifest.pub engine/manifest/keys/current.pub
   ```

2. Make the spare pair the same way, with another password and on another medium that is kept
   somewhere else:

   ```bash
   minisign -G -E -p <other-offline>/moonreel-manifest-spare.pub -s <other-offline>/moonreel-manifest-spare.key
   cp <other-offline>/moonreel-manifest-spare.pub engine/manifest/keys/spare.pub
   ```

3. Make a copy of each secret file, and sign something with every copy to see that it can be
   read.
4. Commit the two `.pub` files, together. Never a `.key` file.

`-E` asks for Ed25519. The app reads no other kind, and the build fails on one.

minisign stops when one of the two files is there already. **Never add `-f`**, which it suggests
then: it also overwrites a secret key. Give the new pair another name instead. This is why the
public key is not made in `keys/`, where a file always is.

Until both files are there, they say `PLACEHOLDER`, and a build trusts no list and asks for
none. A build with `MOONREEL_PUBLISH=1`, which a release build has to set, refuses to go on
without them.

## A new pack

1. Read upstream's difference between the last supported commit and the new one, every line.
   Write a new bridge if it needs one, record the fixtures, run the engine tests and the
   live check ([docs/12](../../docs/12-updates.md#publishing-an-engine-pack-when-upstream-changes)).
2. Push the bridge. The list names the commit that has it, so that commit has to be public
   first. A bridge that a list names is never edited or removed: a change is a new folder.
3. Add the pack's entry to `manifest.source.json`, with `released_at` and with any `sha256`
   and `size`. Set the previous pack to `"state": "superseded"`. If the new one needs a newer app, leave
   the previous one `current` and give it a `max_app_version` just below that app.
4. Take the checksums from the script **that was read**, on disk. A checksum of a fresh
   download would sign whatever the network gave that day:

   ```bash
   node engine/manifest/build.mjs --pin <id> <path to the ani-cli that was read>
   ```

5. Check the source, then that every address gives exactly these files:

   ```bash
   node engine/manifest/build.mjs --check --online
   ```

6. Fetch the published `engine-manifest.signed` and build the next list from it. The very first
   list has none: `--first` in place of `--previous …`.

   ```bash
   node engine/manifest/build.mjs --build --previous <engine-manifest.signed>
   ```

7. Read every difference with the command it prints. This is the last look before the signature.
8. Sign with the **current** key. `--build` prints the command with the right number. If the previous
   list is signed with the spare key, it names that one, and `--join` takes no other
   ([why](#when-a-key-is-lost-or-stolen)):

   ```bash
   minisign -S -s <offline>/moonreel-manifest.key -x engine/manifest/out/manifest.json.minisig -t "moonreel engine manifest, sequence <n>" -m engine/manifest/out/manifest.json
   ```

   Never with `-l`: the app refuses signatures of the old kind.

9. Check the signature and write the one file that is published:

   ```bash
   node engine/manifest/build.mjs --join
   ```

10. Put `engine/manifest/out/engine-manifest.signed` on the branch `engine` of this repository, as
    its only file, and on the mirror if there is one. Commit the changed `manifest.source.json`.

A message to the users goes the same way, from step 5. The builder refuses links and markup,
but it cannot know the name of the source: **never write it in a message or in `notes`**.

## A new version of a tool

The entries under `tools` say where the app gets yt-dlp, ffmpeg and curl-impersonate. When a
pin changes is in [docs/12](../../docs/12-updates.md#updating-tool-pins).

1. Choose a release that is **at least 14 days old**, so that a bad or a stolen one has had time
   to be noticed. A security fix need not wait. Read its release notes and its licence. Never a
   "nonfree" build of ffmpeg.
2. Take the address of the release itself, never one with `latest` in it. ffmpeg comes from
   `FFmpeg-Builds/FFmpeg-Builds`, in the build "with shared parts" (`gpl-shared`), from the release
   branch and not from `master`. That project deletes a daily build after two weeks and keeps
   the last one of each month, so only that one can be pinned. The builder takes a build from
   the last three days of a month that is over. **Look at the project's releases for a later
   one of that month**: the builder cannot know of it, and `--check --online` finds the file until it is
   deleted.

   A security fix may need a build of the month that runs. `--short-lived` with `--check` and `--build`
   lets it pass and prints when it is deleted. **Publish a list with another build before that
   day**, or nobody can install ffmpeg any more: with a newer one of the same month, again with
   `--short-lived`, or with the last one once the month is over. `--build` refuses the old one when its
   two weeks are over, and as soon as the month is. `--check --short-lived` only warns then.

3. Write the new values into the tool's entry in `manifest.source.json`: `version`, `urls`, `keep`
   and `bin`. Its `os` is `linux` and its `arch` is `x86_64`; the builder takes nothing else. The
   version is also a folder name, so another file needs another version.
4. Download the files and compare them with the checksums their project publishes. Then write
   the checksum of each file on disk:

   ```bash
   node engine/manifest/build.mjs --pin-tool <tool> <os> <arch> <the downloaded file>
   ```

5. Write the number that this prints into `unpacked_size`. It unpacks the file with the code of
   the app and starts nothing:

   ```bash
   cargo run -p moonreel-tools --features managed --example unpacked_size -- <tool> <os> <arch> <the downloaded file>
   ```

6. Go on [from step 5 above](#a-new-pack).

## Withdrawing a pack

Set its entry to `"state": "revoked"` and go on from step 5. Never delete the entry: an app
leaves a pack that is not listed too, but does not say why, and does not know that its script
is bad.

The builder names the app versions that are left without a `current` pack. Those apps stop playing
until there is one, unless they still have an older pack that is good. So set an older good pack
for them back to `current` if there is one. Only if there is none, add `--without-current` to `--check`
and `--build`.

The app also withdraws the pack's script, unless another pack of the list still uses it: then
it was the bridge that was bad.

## When a key is lost or stolen

**The current key.** There is one published file with one signature, so the spare key takes over
for good:

1. Take the last list **that you signed yourself**, from the history of the branch `engine` or a copy
   of your own, not the published one: a thief may have published it, with a `sequence` so high
   that none is left after it. Pass it as `--previous` and build a list as above. The builder
   refuses a `sequence` above a million.
2. Sign the new list with the **spare** key, then `--join --spare`, and publish it. An app takes it
   whatever `sequence` the current key has used, and from then on never takes a list by the old
   current key. This cannot be undone. Until the next step is released, sign every further list
   with the spare key too.
3. Make a new pair [as above](#once-the-keys), under a name that is not taken. Copy `spare.pub` over
   `current.pub`, then the new public key over `spare.pub`, and release an app version with them.
4. Go on signing with the key that was the spare. Old versions know it as their spare key and
   the new one as its current key. `--join` no longer needs `--spare`.

**The spare key.** Make a new pair in the same way, copy its public key over `spare.pub` and release
an app version. Lists are signed with the current key as before.

**Both.** Two new pairs and a new app version. Older versions keep what they have and get no list
any more.

## With each app release

- Write the `sequence` of the published list into `min-sequence`. A new installation has seen
  no list yet, and this keeps it from taking an older one.
- Build with `MOONREEL_PUBLISH=1`.

## Options of `build.mjs`

| Call                                   | Does                                                                                                                                                                                                |
| -------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--check`                              | Offline: the source follows the rules and agrees with `bundled.json` and the bridges                                                                                                                |
| `--check --online`                     | Also fetches every address, follows a redirect only where the app would, and compares                                                                                                               |
| `--pin <id> <file>`                    | Writes the checksums of a pack from the script on disk and the bridge in the repository                                                                                                             |
| `--pin-tool <tool> <os> <arch> <file>` | Writes the checksum of a tool from the downloaded file. Clears `unpacked_size` if it was another file                                                                                               |
| `--build --previous <file>`            | Compares with the previous list and writes `out/manifest.json`                                                                                                                                      |
| `--join`                               | Checks the signature against `keys/` and writes `out/engine-manifest.signed`                                                                                                                        |
| `--without-current`                    | With `--check` or `--build`: allow app versions without a `current` pack. CI checks with it, so that a withdrawal can be committed                                                                  |
| `--short-lived`                        | With `--check` or `--build`: allow an ffmpeg build of a month that is not over, for its two weeks, and print when it is deleted. With `--check` a later day only gives a warning: CI checks with it |
| `--drop <id>`, `--unrevoke <id>`       | With `--build`: allow what is refused otherwise. A dropped pack is no longer used where it is installed                                                                                             |
