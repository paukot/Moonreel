# 13. Legal and distribution notes

**This document is not legal advice.** It was written by a software design assistant,
not a lawyer. It records the risks that were raised, the choices that were made, and the
engineering measures that follow from them. Before the first public release, the
publisher should put the questions in [Open questions for a lawyer](#open-questions-for-a-lawyer)
to someone qualified in the publisher's own country.

## The plain position

- Moonreel is a library and a player for video files that are already on the user's
  computer ([D5](17-decisions.md), [D8](17-decisions.md)).
- It hosts no video, holds no list of links to video, looks for none and downloads none
  ([D10](17-decisions.md)). There is no scraper and no download manager in it
  ([`AGENTS.md`](../AGENTS.md)).
- It only reads the folders it is given: it never renames, moves, changes or deletes a file
  there ([G70](17-decisions.md)).
- Where a file came from, Moonreel does not know and does not ask. Whether a person may
  have a given file is that person's matter, as with any media player.
- What it fetches is information about shows: titles, pictures and descriptions from
  AniList, episode titles from Kitsu, skip times from AniSkip. With an account that the
  user connects, it reads and changes that user's own list at AniList or MyAnimeList. All
  of it goes through the documented interfaces of those services
  ([Network endpoints](#network-endpoints)).

A public release under the publisher's own GitHub identity, unsigned, on GitHub and the
AUR, was chosen with the above known ([D2](17-decisions.md), [D3](17-decisions.md)).

Until 2026-12-28 the design was another one: Moonreel started a third-party script that
found streams. That is gone from the code ([G73](17-decisions.md)). The commits of that
time are still in the history of the repository.

## What the risks are

| Risk | How it could happen | Likelihood (a judgement, not a fact) | Effect |
|---|---|---|---|
| A service ends or limits access | AniList blocks or throttles a client; MyAnimeList's agreement lets it revoke a client at will | Possible at any time | Without AniList nothing new can be looked up; what is cached stays, and the local library plays. Sync with that service stops ([08](08-metadata-and-trackers.md#terms-moonreel-must-respect)) |
| Pictures and texts of others | Cover art and descriptions belong to their owners. The app shows them from AniList and keeps copies on the user's computer; the project would publish them itself in a screenshot | In the project's own hands | A complaint about the README or the release page ([rule 3](#the-projects-public-face)) |
| Name and look | Another product is called Moonreel, or the layout is taken for someone's trade dress | Low | A request to rename or to change the look ([Names and marks](#names-and-marks)) |
| Source of bundled programs | The AppImage carries mpv, FFmpeg's libraries and WebKitGTK under the GPL and LGPL; a release that does not say where their source is breaks those licences | In the project's own hands | [Third-party components](#third-party-components) |
| Repository takedown | A notice to GitHub about any of the above, or about the history of the repository | Low | Repository and releases disappear until resolved; installed copies keep working ([plan](#if-the-repository-is-taken-down)) |
| Claims against users | For files they hold, not for using a player | Varies by country and by file | Users carry this themselves |

## Measures built into the design

These lower exposure. None of them is a promise.

| Measure | Where |
|---|---|
| No code finds, fetches or downloads video | [D8](17-decisions.md), [D10](17-decisions.md), [`AGENTS.md`](../AGENTS.md) |
| Library folders are only read | [G70](17-decisions.md), [04](04-local-library.md#core-invariants) |
| Only documented interfaces of named services, on a list of hosts that a test enforces | [Network endpoints](#network-endpoints) |
| No monetisation of any kind, ever: no donations, sponsors, ads or paid tiers | [D2](17-decisions.md) |
| No wording that promises content | [The project's public face](#the-projects-public-face) |
| No telemetry, no accounts of Moonreel's own, no server of its own | [Privacy](#privacy) |
| A first-run notice the user must acknowledge | [In-app notices](#in-app-notices) |
| Adult-flagged titles filtered from the catalog | [G9](17-decisions.md) |
| No tracker client ID is in the repository | [08](08-metadata-and-trackers.md#client-identifiers), [`AGENTS.md`](../AGENTS.md) |
| The app keeps working if the repository disappears | [Plan](#if-the-repository-is-taken-down) |

## Licence

Moonreel is **GPL-3.0-or-later** ([D12](17-decisions.md)).

- Every source file carries `SPDX-License-Identifier: GPL-3.0-or-later`
  (`npm run spdx:check`).
- `LICENSE` (the GPL text) is in the repository root and inside every package.
- The About screen shows the licence, a link to the source, and the third-party list. In a
  published build the link leads to the exact source of the running version (the release tag),
  and otherwise to the repository.
- Contributions are accepted under the same licence; no contributor agreement.

### Third-party components

Licences of the npm packages and Rust crates were read from the registries on 2026-12-25
([19](19-stack.md)); the other rows are stated from general knowledge of each project.
**Check each against the version actually shipped.** The list a built app carries is
made by `npm run notices` (`scripts/third-party.mjs`), which every build runs: the crates
of the target that is built (as `cargo tree` resolves them, without what only tests switch
on), the npm packages of the interface, SQLite, the Rust standard library, Tailwind CSS and
the GStreamer plugin below, each with the licence and notice files its package ships, or
else the standard text of one of its licences, marked as such. Those of the standard library come from the toolchain that
builds. It fails on a licence outside the list of
[19](19-stack.md#dependencies-and-the-supply-chain) and where no text can be had. It
writes `third-party.json`, which About shows, and `THIRD-PARTY-LICENSES.txt` for the
packages; both go into the app with the GPL text.

| Component | Licence | How Moonreel uses it | Obligation |
|---|---|---|---|
| mpv, libmpv | GPL-2.0-or-later (LGPL builds exist) | libmpv linked, and bundled in the AppImage; `mpv` executable bundled in the AppImage | For every bundled binary: licence text and the corresponding source (see below) |
| FFmpeg libraries (inside mpv builds) | LGPL or GPL depending on the build; never use a "nonfree" build | Bundled with libmpv | Same |
| mpv, VLC, Syncplay and ffmpeg of the user's system | Their own | Started as programs when they are there. Moonreel ships none of them, and installs none ([G73](17-decisions.md)) | None |
| WebKitGTK (inside the AppImage) | LGPL-2.1-or-later and BSD | Bundled | Licence texts; source availability |
| Tauri, React, Vite, Tailwind CSS, TanStack, Zustand, i18next, React Router, Base UI (the list is in [19](19-stack.md#frontend)) | MIT (Tauri: MIT or Apache-2.0) | Linked | Notices in the third-party list |
| clsx, tailwind-merge (MIT) and class-variance-authority (Apache-2.0) | As named | Linked | Notices in the third-party list |
| Rust crates (sqlx, reqwest, gilrs, keyring, notify, souvlaki, tracing and others; the list is in [19](19-stack.md#rust)) | MIT or Apache-2.0, except `libmpv2`, which is LGPL-2.1 (read from the registry on 2026-12-25), `notify`, which is CC0-1.0 (read from version 8.2.0), `unicode-normalization`, which is MIT or Apache-2.0 and also Unicode-3.0 for its data (read from version 0.1.26), `rfd`, under the dialog plugin, which is MIT (read from version 0.18.0), and `ksni`, which Tauri's tray feature brings in, which is the Unlicense (read from version 0.3.9) | Linked | Notices, with the Unicode licence for `unicode-normalization`; LGPL-2.1 is compatible with GPL-3.0-or-later. CI refuses any licence outside the allowed list ([19](19-stack.md#dependencies-and-the-supply-chain)) |
| SQLite | Public domain | Compiled in through sqlx | None |
| Rust standard library, and the crates it is made of | MIT or Apache-2.0, with parts under Unicode-3.0 and BSD-2-Clause (read from the notice of toolchain 1.101.0) | Compiled in | Its notices, from `share/doc/rust` of the toolchain |
| GStreamer plugin of Tauri (`libgsttauriasset.so`, release `gst-plugin-tauri-v0.0.2`) with the crates built into it | MIT, chosen where a crate offers more (read from that release's lock file and crates) | Put by the bundler into every `.deb` and `.rpm`, with no setting against it (read at CLI 2.13.1), and so into `moonreel-bin`. Not used: the WebView plays no media | Notices, kept in `packaging/gst-plugin-tauri.txt`; the list in the app names it, the packages without it included |
| Lucide icons | ISC | Bundled | Notice |
| Manrope font | SIL Open Font License 1.1 | Bundled | Ship the OFL text; do not sell the font by itself |

**Corresponding source for bundled GPL binaries.** Where a package contains GPL or LGPL
binaries Moonreel did not build from its own repository (mpv, libmpv, FFmpeg libraries, WebKitGTK
in the AppImage), the release must say exactly which
upstream version or distribution source package each came from and keep those sources
obtainable (a link to the pinned tag or source package, mirrored in the release if the
origin might disappear). The build scripts record this in a `THIRD-PARTY-SOURCES.md`
attached to each release.

For the AppImage, `packaging/third-party-sources.sh` writes it from the package database of
the build image: every bundled Debian package with its version and its source on
`snapshot.debian.org`, which keeps every version, and by hand the few parts that are not
Debian's: the programs and scripts that start the app, the AppImage runtime, and what is
linked into the runtime, libfuse under the LGPL among it. Nothing is mirrored. The script
still writes a row for the streaming script of the old app, which no package holds. The licence
texts of the Debian packages are inside the image, under `usr/share/doc/<package>/copyright`,
and those of the other parts under `usr/share/doc/appimage-parts/`
(`packaging/appimage/licences/`, read at the versions above).

### Licence exceptions

A licence outside the list of [19](19-stack.md#dependencies-and-the-supply-chain) is
allowed only by name, here and in `scripts/licenses-check.mjs`. The first four were
explicitly approved on 2026-12-26. None of it is shipped.

| Package | Licence | Why it is in |
|---|---|---|
| `lru-cache` (npm, below jsdom) | BlueOak-1.0.0 | Build and test only |
| `graceful-fs` (npm, below Tailwind's Vite plugin) | BlueOak-1.0.0 | Build only; arrives with Tailwind |
| `@google/design.md` (npm) | None stated in the package | Development tool that lints `DESIGN.md`; arrives with the design checks |
| `tslib` (npm, bundled inside `@tailwindcss/oxide-wasm32-wasi`) | 0BSD | Build only; arrives with Tailwind |
| `format` (npm, below `@google/design.md`) | None stated in the lock file; MIT in the package's old `licenses` field | Development only; arrives with the design checks |

### Names and marks

- "Moonreel" was checked for clashes on GitHub, npm, crates.io, PyPI and the AUR
  ([D1](17-decisions.md)). **No trademark search was done.**
- "AniList", "MyAnimeList", "Kitsu", "AniSkip", "mpv", "VLC" and "Syncplay" are
  used as plain text only, to say what Moonreel connects to. No logos, no use in the app
  name or icon. AniList's naming rule and MyAnimeList's mark rule are in
  [08](08-metadata-and-trackers.md#terms-moonreel-must-respect).
- The layout works the way people know it from watching films at home. The look of
  another service is not taken over: no red on black, and nobody else's letterforms,
  sounds, artwork or names ([D13](17-decisions.md),
  [01](01-product-scope.md#anti-goals), [`DESIGN.md`](../DESIGN.md)).

## Distribution

| Channel | What | Notes |
|---|---|---|
| GitHub repository | Source, issues | Under the publisher's account |
| GitHub Releases | AppImage, `.tar.gz`, `.deb`, `.rpm`, checksums | Unsigned builds; SHA-256 sums published. The files of the updater come with a signing key ([12](12-updates.md#keys)) |
| `install.sh` in the repository | Installs a release for one user | [11](11-platforms-and-packaging.md#linux-packages) |
| AUR | `moonreel`, `moonreel-bin` | Maintained by the publisher |
| Not used | Flathub, Snap Store, any other store | [D3](17-decisions.md) |

Third parties may package Moonreel elsewhere; the licence allows it. The README states
which channels are official.

### The project's public face

Rules for the README, release notes, website (if any), screenshots and the issue
tracker:

1. Describe what the app is: a library and player for the user's own files. Do not write
   "free anime" or "no subscription needed", and name no paid service as something
   Moonreel replaces.
2. Name no place to get video from, and link none.
3. Screenshots use placeholder posters or the project's own artwork, not real cover art.
4. The README carries the disclaimer below and links to this document.
5. Issue tracker rules, in the issue template: no links to streams or streaming sites, and
   no requests for a source of video. Such issues are closed with a standard reply.
6. No Discord server, subreddit or other community space is run by the project before
   1.0; each one is another place to moderate.

**README disclaimer**, as the README has it:

> Moonreel is a local media library and player wrapper. It does not include any streaming
> scrapers, downloaders or third-party video sources; you bring your own files. Moonreel is
> not affiliated with AniList, MyAnimeList, Kitsu or any studio. Free software under the
> GPL-3.0-or-later, provided without warranty.

### In-app notices

- **First run** (the checkbox of the first setup step): "I understand that Moonreel plays
  my local media files and fetches metadata from AniList and Kitsu." The "What does this
  mean?" link shows the disclaimer of the app, the sentence "Your anime files stay
  untouched in the folders you choose.", and what Moonreel contacts and when, as on the
  Privacy page. Until it is accepted, Moonreel asks nobody anything by itself
  ([08](08-metadata-and-trackers.md#what-is-fetched), [12](12-updates.md#the-app)).
- **The disclaimer of the app:** "Moonreel is a local-first desktop anime library and video
  player wrapper. It does not host, stream, or distribute any video, and it never modifies,
  renames, or deletes files in your library folders. Metadata and optional skip times are
  fetched from public APIs (AniList, Kitsu, AniSkip). Moonreel is not affiliated with
  AniList, MyAnimeList, Kitsu, or any studio or streaming service. It is free software
  under the GPL-3.0-or-later, provided without warranty."
- **About:** that disclaimer, the licence, the third-party list, the link to the source,
  and the buttons for reporting a problem.
- **Tracker pages:** no notice of their own. A line that Moonreel is not an official client
  of either service is not there.

### If the repository is taken down

What still works with the repository gone: everything in installed copies, because
nothing at run time depends on the repository except update checks.

| Item | Effect of a takedown | Mitigation built in |
|---|---|---|
| Installed apps | Keep running | None needed |
| App updates | Stop (the address answers 404) | On the beta channel the check fails quietly. On the stable channel the 404 cannot be told from "no release yet", so the settings go on saying that Moonreel is up to date. A second address can be added in a release beforehand |
| `install.sh` | Stops: it reads the releases of the repository | None |
| The AUR packages | Stop building: both fetch from the repository | None |

How to respond to a notice is not an agent's to decide. A DMCA counter-notice is a sworn
legal statement that invites a lawsuit; never send one without a lawyer. The default
response should be to comply and take stock.

## Privacy

Moonreel has no server. Nothing is collected, and there is no analytics or crash
reporting.

| Data | Where it lives | Leaves the machine? |
|---|---|---|
| Watch history, progress, watchlist, notes | Local database | Only to a tracker the user connected: the entry of the show ([08](08-metadata-and-trackers.md#sync)); notes only when the user turns that on. Positions inside an episode never leave |
| The library: folders, file names, what was matched | Local database | The titles read from names are sent to AniList to find the show ([04](04-local-library.md#4-match)). Paths are not |
| Tracker tokens | OS keychain, or a 0600 file where there is none ([07](07-data-and-storage.md#secrets)) | Sent only to their own service |
| Search queries | Recent-search list (local; `search.remember` turns it off) | Sent to AniList |
| Logs | Local files | Only if the user exports diagnostics and shares the file ([10](10-errors-and-recovery.md#diagnostics-bundle)) |

### Network endpoints

Every host Moonreel contacts, why, and what it learns besides the user's IP address.
Settings → Privacy and the first-run notice show the same list from the code. Nothing else
is ever contacted ([01](01-product-scope.md#anti-goals)): the HTTP client refuses every
other host, also as the target of a redirect, and a test holds this table to its list
([15](15-testing.md#network-allow-list)).

| Host | Contacted by | When | Learns |
|---|---|---|---|
| `graphql.anilist.co` | Moonreel | Home, Browse, Schedule, show pages, search, matching local folders, shows of the library with no details yet (by itself, once the first-run notice is accepted), Retry of the offline banner; with an AniList account, sign-in, sync and [what the account holds beside its list](08-metadata-and-trackers.md#the-anilist-account) | Titles and IDs looked up; with an account, the user's list, favourites, votes on recommendations and likes, and the changes to them |
| `s4.anilist.co` (AniList's image host) | Moonreel | Posters, banners and portraits, cached afterwards | Which pictures |
| `api.aniskip.com` | Moonreel | At the start of a play, unless `playback.skip_times` is off | The show's MyAnimeList ID, the episode number and the length of the file |
| `kitsu.app` | Moonreel | When a show's page or the player lists its episodes, at most once in 7 days for a show that Kitsu knows. No account | The show's AniList ID |
| `myanimelist.net`, `api.myanimelist.net` | Moonreel | Only with a MyAnimeList account: the first for the tokens of a sign-in and their renewal, the second for the list, the statistics, the suggestions and what is thought of a show. The browser comes back to a port of this computer that no other computer can reach | The user's list and the changes to it; which show's details are open |
| `github.com`, `raw.githubusercontent.com`, `codeload.github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com` | Moonreel | The check for a new version, and the download of one on a click ([12](12-updates.md#the-app)). Only a build with an updater key asks at all | That a copy of Moonreel looked for a new version |
| The user's browser → `anilist.co`, `github.com`, `myanimelist.net`, `www.youtube.com`, `www.dailymotion.com`, and the pages AniList names for a show | The browser | Tracker sign-in; the page of a show, a person or a review at AniList; a trailer; the official pages of a show; the page of a new version; from About the source, the releases and the form for a problem. On GitHub only pages of Moonreel's own repository are opened | Whatever the user enters there, and which page was opened |

Of the five hosts of GitHub, the app names two: `github.com` for the list of the stable
channel and `raw.githubusercontent.com` for that of the beta channel. The other three are
where GitHub sends a download on. It sent release files from
`release-assets.githubusercontent.com` and source archives from `codeload.github.com`
(seen on 2026-12-27); `objects.githubusercontent.com` was not seen then, but GitHub still
lists it as its own.

Moonreel's own requests go over HTTPS on port 443 and send the user agent
`Moonreel/<version>`. They use the proxy of `network.proxy`, or the one of the
environment. The WebView makes no network requests at all
([03](03-architecture.md#security-model)). A player that Moonreel starts is given a local
file and asks nobody on Moonreel's behalf.

The Privacy page says of `kitsu.app` "Only once you connect that tracker" and "Changes to
your list". That is the text of the trackers and wrong for Kitsu, which is asked without
an account, as this table says.

## Terms of the services used

Summarised with the measures in
[08](08-metadata-and-trackers.md#terms-moonreel-must-respect). The short version:

- **AniList:** free for non-commercial use; no bulk collection; no competing list
  service. Moonreel fits, as long as it stays free and caches only what users view.
- **MyAnimeList:** its API agreement lets MAL revoke a client at will and asks for the
  client ID to be kept confidential. MAL sync is offered by decision
  ([D7](17-decisions.md)); the design assumes that a client can be revoked.
- **Kitsu:** asked for episode titles without an account. Its terms were not read (its
  documentation could not be fetched); **check**.
- **AniSkip:** community service; used lightly and optionally.

## Open questions for a lawyer

1. What should the publisher do, concretely, on receiving a takedown notice or a
   cease-and-desist letter?
2. Are the first-run notice and the README disclaimer worded sensibly, and do they help or
   hurt?
3. Does the history of the repository, which holds the design of before 2026-12-28, carry
   a risk of its own, and should it be kept?
4. Is a trademark search for "Moonreel" worth doing before release?
5. Are links to `snapshot.debian.org` enough as the corresponding source of the GPL and
   LGPL binaries inside the AppImage, or does the release have to carry the sources?
6. The interface has a layout common to many streaming services (a billboard, rows of
   cards, a title page), with its own colours, name, icon and texts. Is such a layout a
   risk by itself, and how much likeness should be stayed clear of?
7. Showing and caching cover art and descriptions from AniList in the app: does that need
   more than AniList's terms allow for?
