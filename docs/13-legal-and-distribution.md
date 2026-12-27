# 13. Legal and distribution notes

**This document is not legal advice.** It was written by a software design assistant,
not a lawyer. It records the risks that were raised, the choices that were made, and the
engineering measures that follow from them. Before the first public release, the
publisher should put the questions in [Open questions for a lawyer](#open-questions-for-a-lawyer)
to someone qualified in the publisher's own country.

## The plain position

- Moonreel hosts no video and contains no list of video links.
- It runs ani-cli, which reads a third-party streaming site. That site, as far as anyone
  can tell, does not hold licences for what it streams.
- A person who watches or downloads through Moonreel is therefore accessing unlicensed
  copies. Whether that is lawful for them, and whether distributing a tool that makes it
  easy is lawful for the publisher, depends on the country. In several countries the answer
  for at least one of those questions is "no" or "unclear".
- ani-cli has been public on GitHub for years with a large following. That shows such a
  project *can* stay up; it is not evidence that it is lawful, and a polished app for
  non-technical users is more visible than a shell script.

A public release under the publisher's own GitHub identity, unsigned, on GitHub and the
AUR, was chosen with the above known ([D2](17-decisions.md), [D3](17-decisions.md)).

## What the risks are

| Risk | How it could happen | Likelihood (a judgement, not a fact) | Effect |
|---|---|---|---|
| Repository takedown | A rights holder sends GitHub a DMCA notice | The most likely of these, if the project becomes popular | Repository and releases disappear until resolved; installed copies keep working ([plan](#if-the-repository-is-taken-down)) |
| A tracker revokes API access | MyAnimeList's agreement forbids use with infringing tools; AniList and Kitsu can also block a client | Possible at any time | Sync with that service stops; handled in [08](08-metadata-and-trackers.md#service-details) |
| AUR package removal | A report to the AUR maintainers | Low; ani-cli itself is packaged there | Users install from GitHub instead |
| Legal action against the publisher personally | A rights holder pursues the publisher of the tool | Low for a free hobby project, but not zero, and it depends heavily on country | Serious. This is the question for a lawyer |
| Claims against users | Rights holders or ISPs acting on streaming or downloading | Varies by country; downloads leave files on disk | Users carry this themselves; the app says so honestly |

Two pieces of case law worth knowing by name, because they concern
exactly this kind of product (described from general knowledge; a lawyer should confirm
how they apply):

- **EU, "Filmspeler" (Court of Justice, C-527/15, 2017).** Selling a media player
  preconfigured with add-ons that link to unlicensed streams was held to be a
  "communication to the public", an act reserved to rights holders. The same judgment
  said that streaming from an unlawful source is not covered by the exception for
  temporary copies. The seller there acted for profit and advertised free access to
  paid content; both facts mattered. Moonreel is free and must never advertise that way,
  which weakens the comparison but does not remove it.
- **US, inducement (Supreme Court, *MGM v. Grokster*, 2005).** Distributing a tool "with
  the object of promoting its use to infringe" creates liability. How a project
  describes itself is evidence of that object.

Two precedents about hosting (from memory): GitHub removed youtube-dl in 2020 after an
industry notice and restored it weeks later; the manga reader Tachiyomi ended
development in 2024 after a publisher's legal demand. Projects in this area do get
noticed.

## Measures built into the design

These lower exposure. None of them makes the project safe.

| Measure | Where |
|---|---|
| Moonreel contains no scraping code of its own except the small bridge, and does not store the upstream script in its repository | [G12](17-decisions.md), [04](04-engine-ani-cli.md) |
| No source site is named in the UI, the README, release notes or marketing | [The project's public face](#the-projects-public-face) |
| No monetisation of any kind, ever: no donations, sponsors, ads or paid tiers | [D2](17-decisions.md) |
| No wording that promises free access to paid content | Below |
| No bulk or scheduled requests to the source; no public CI job that touches it | [01](01-product-scope.md#anti-goals), [G13](17-decisions.md) |
| No telemetry, no accounts, no server of Moonreel's own | [Privacy](#privacy) |
| A first-run notice the user must acknowledge | [In-app notices](#in-app-notices) |
| Adult-flagged titles filtered from the catalog | [G9](17-decisions.md) |
| The MyAnimeList client ID kept out of the repository (the AniList one is public and committed, [G39](17-decisions.md)); MyAnimeList sync survives revocation | [08](08-metadata-and-trackers.md#service-details) |
| The app keeps working if the repository disappears | [Plan](#if-the-repository-is-taken-down) |

## Licence

Moonreel is **GPL-3.0-or-later** ([D12](17-decisions.md)).

- Every source file carries `SPDX-License-Identifier: GPL-3.0-or-later`. The bridge
  files do too; they load ani-cli's functions and are a combined work with it.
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
on), the npm packages of the interface, ani-cli, SQLite and the Rust standard library, each
with the licence and notice files its package ships, or else the standard text of one of
its licences, marked as such. Those of the standard library come from the toolchain that
builds. It fails on a licence outside the list of
[19](19-stack.md#dependencies-and-the-supply-chain) and where no text can be had. It
writes `third-party.json`, which About shows, and `THIRD-PARTY-LICENSES.txt` for the
packages; both go into the app with the GPL text.

| Component | Licence | How Moonreel uses it | Obligation |
|---|---|---|---|
| ani-cli | GPL-3.0-or-later | One version bundled in the installer; others downloaded from upstream | Ship the licence; the script is its own source; credit the authors |
| mpv, libmpv | GPL-2.0-or-later (LGPL builds exist) | libmpv linked and bundled on Windows, macOS and in the AppImage; `mpv` executable bundled in the AppImage | For every bundled binary: licence text and the corresponding source (see below) |
| FFmpeg libraries (inside mpv builds) | LGPL or GPL depending on the build; never use a "nonfree" build | Bundled with libmpv | Same |
| ffmpeg, yt-dlp, Git for Windows, curl-impersonate as managed tools | GPL / Unlicense (yt-dlp's release binaries are GPL-3.0-or-later as a whole) / GPL-2.0 and others / MIT | **Downloaded from their own release pages** onto the user's machine, not redistributed by Moonreel | None beyond naming them; this is one reason for [G11](17-decisions.md) |
| WebKitGTK (inside the AppImage) | LGPL-2.1-or-later and BSD | Bundled | Licence texts; source availability |
| WebView2 bootstrapper (inside the Windows installer) | Microsoft's redistribution terms | Bundled | **Check** the current terms |
| Tauri, React, Vite, Tailwind CSS, TanStack, Zustand, i18next, React Router, Base UI (the list is in [19](19-stack.md#frontend)) | MIT (Tauri: MIT or Apache-2.0) | Linked | Notices in the third-party list |
| clsx, tailwind-merge (MIT) and class-variance-authority (Apache-2.0) | As named | Linked | Notices in the third-party list |
| Rust crates (sqlx, reqwest, gilrs, keyring, souvlaki, tracing and others; the list is in [19](19-stack.md#rust)) | MIT or Apache-2.0, except `libmpv2`, which is LGPL-2.1 (read from the registry on 2026-12-25), `unicode-normalization`, which is MIT or Apache-2.0 and also Unicode-3.0 for its data (read from version 0.1.26), `rfd`, under the dialog plugin, which is MIT (read from version 0.18.0), and `ksni`, under the tray, which is the Unlicense (read from version 0.3.9) | Linked | Notices, with the Unicode licence for `unicode-normalization`; LGPL-2.1 is compatible with GPL-3.0-or-later. CI refuses any licence outside the allowed list ([19](19-stack.md#dependencies-and-the-supply-chain)) |
| SQLite | Public domain | Compiled in through sqlx | None |
| Rust standard library, and the crates it is made of | MIT or Apache-2.0, with parts under Unicode-3.0 and BSD-2-Clause (read from the notice of toolchain 1.101.0) | Compiled in | Its notices, from `share/doc/rust` of the toolchain |
| GStreamer plugin of Tauri (`libgsttauriasset.so`, release `gst-plugin-tauri-v0.0.2`) with the crates built into it | MIT, chosen where a crate offers more (read from that release's lock file and crates) | Put by the bundler into every `.deb` and `.rpm`, with no setting against it (read at CLI 2.13.1), and so into `moonreel-bin`. Not used: the WebView plays no media | Notices, kept in `packaging/gst-plugin-tauri.txt`; the list in the app names it on Linux, the packages without it included |
| liblzma (xz) | 0BSD, the library part (read from `liblzma-sys` 0.4.11) | Compiled in through `liblzma` | None |
| Lucide icons | ISC | Bundled | Notice |
| Manrope font | SIL Open Font License 1.1 | Bundled | Ship the OFL text; do not sell the font by itself |

**Corresponding source for bundled GPL binaries.** Where a package contains GPL or LGPL
binaries Moonreel did not build from its own repository (mpv, FFmpeg libraries, WebKitGTK
in the AppImage; libmpv on Windows and macOS), the release must say exactly which
upstream version or distribution source package each came from and keep those sources
obtainable (a link to the pinned tag or source package, mirrored in the release if the
origin might disappear). The build scripts record this in a `THIRD-PARTY-SOURCES.md`
attached to each release.

For the AppImage, `packaging/third-party-sources.sh` writes it from the package database of
the build image: every bundled Debian package with its version and its source on
`snapshot.debian.org`, which keeps every version, and by hand the few parts that are not
Debian's: the programs and scripts that start the app, the AppImage runtime, and what is
linked into the runtime, libfuse under the LGPL among it. Nothing is mirrored. The licence
texts of the Debian packages are inside the image, under `usr/share/doc/<package>/copyright`,
and those of the other parts under `usr/share/doc/appimage-parts/`
(`packaging/appimage/licences/`, read at the versions above).

### Licence exceptions

A licence outside the list of [19](19-stack.md#dependencies-and-the-supply-chain) is
allowed only by name, here and in `scripts/licenses-check.mjs`. These were explicitly
approved on 2026-12-26. None of it is shipped.

| Package | Licence | Why it is in |
|---|---|---|
| `lru-cache` (npm, below jsdom) | BlueOak-1.0.0 | Build and test only |
| `graceful-fs` (npm, below Tailwind's Vite plugin) | BlueOak-1.0.0 | Build only; arrives with Tailwind |
| `@google/design.md` (npm) | None stated in the package | Development tool that lints `DESIGN.md`; arrives with the design checks |
| `tslib` (npm, bundled inside `@tailwindcss/oxide-wasm32-wasi`) | 0BSD | Build only; arrives with Tailwind |

### Names and marks

- "Moonreel" was checked for clashes on GitHub, npm, crates.io, PyPI and the AUR
  ([D1](17-decisions.md)). **No trademark search was done.**
- "AniList", "MyAnimeList", "Kitsu", "mpv", "VLC", "IINA" and "Syncplay" are
  used as plain text only, to say what Moonreel connects to. No logos, no use in the app
  name or icon. AniList's naming rule and MyAnimeList's mark rule are in
  [08](08-metadata-and-trackers.md#terms-moonreel-must-respect).
- The visual design must not resemble a licensed streaming service
  ([01](01-product-scope.md#anti-goals), [`DESIGN.md`](../DESIGN.md)).

## Distribution

| Channel | What | Notes |
|---|---|---|
| GitHub repository | Source, issues | Under the publisher's account |
| GitHub Releases | AppImage, `.deb`, `.rpm`, Windows installer and portable zip, macOS `.dmg`, checksums, updater files | Unsigned builds; SHA-256 sums published |
| AUR | `moonreel`, `moonreel-bin` | Maintained by the publisher |
| Not used | Flathub, Snap Store, winget, Chocolatey, Homebrew core, Microsoft Store, Mac App Store, any mobile store | [D3](17-decisions.md). Each has content rules this app would fail, or needs signing |

Third parties may package Moonreel elsewhere; the licence allows it. The README states
which channels are official.

### The project's public face

Rules for the README, release notes, website (if any), screenshots and the issue
tracker:

1. Describe what the app is: "a desktop client for ani-cli". Do not write "free anime",
   "no subscription needed", or name any paid service as something Moonreel replaces.
2. Do not name or link the source site in any of them. (The provider key inside engine
   pack IDs, which shows on Settings → Engine and in the engine documents, is an
   identifier the code needs, not a link, and is the one exception.)
3. Screenshots use placeholder posters or the project's own artwork, not real cover art.
4. The README carries the disclaimer below and links to this document.
5. Issue tracker rules, in the issue template: no links to streams or streaming sites; no
   requests to add sources; problems with what the source site offers are not Moonreel
   bugs. Such issues are closed with a standard reply.
6. No Discord server, subreddit or other community space is run by the project before
   1.0; each one is another place to moderate.

**README disclaimer (text to ship):**

> Moonreel is a graphical front end for ani-cli. It does not host, store or distribute
> any video. Streams are found by ani-cli on third-party sites that Moonreel's authors do
> not control and are not affiliated with. Whether using such sites is lawful depends on
> where you live; you are responsible for how you use this software. Moonreel is not
> affiliated with ani-cli, AniList, MyAnimeList, Kitsu or any studio or streaming
> service. It is free software under the GPL-3.0-or-later, provided without warranty.

### In-app notices

- **First run** (the checkbox in setup step 1): "I understand that the streams come from
  a third-party site that Moonreel does not control." The "What does this mean?" link
  shows: the README disclaimer; one sentence that downloads are copies saved on this
  computer; and what Moonreel contacts and when, as on the Privacy page.
- **About:** the disclaimer, licence, third-party list, source link.
- **Download dialog:** no extra warning per download; the first-run notice covers it.
- **Tracker pages:** "Moonreel is an unofficial client" next to each sign-in button.

### If the repository is taken down

What still works with the repository gone: everything in installed copies, because
nothing at run time depends on the repository except update checks.

| Item | Effect of a takedown | Mitigation built in |
|---|---|---|
| Installed apps | Keep running | None needed |
| App updates | Stop (endpoint 404) | On the beta channel the update check fails quietly. On the stable channel the 404 cannot be told from "no release yet", so About goes on saying that Moonreel is up to date. A second endpoint can be added in a release beforehand |
| Engine manifest | Stops, if it is only on GitHub | The compiled-in mirror list ([12](12-updates.md#the-manifest)); because the manifest is signed, any static host works |
| Bridge files referenced by the manifest | URLs break | Each file entry takes several URLs; mirror the bridge files with the manifest |
| Upstream script URLs | Unaffected (they point at ani-cli's repository) | If *upstream* is taken down, packs can point to any mirror; the checksum pins the content. The builder takes only upstream's addresses today, so its rule has to change first |
| The escape hatch | Unaffected unless upstream is gone | None |

Open decisions before the first public release, not an agent's to make:

- Whether to set up the mirror now. Recommended: yes, before it is needed; adding one
  later requires an app release that users can no longer be told about.
- Which host. Check its terms of service first.
- How to respond to a notice. A DMCA counter-notice is a sworn legal statement that
  invites a lawsuit; never send one without a lawyer. The default response should be to
  comply and take stock.

## Privacy

Moonreel has no server. Nothing is collected, and there is no analytics or crash
reporting.

| Data | Where it lives | Leaves the machine? |
|---|---|---|
| Watch history, progress, watchlist, notes | Local database | Only to trackers the user connected: status, progress, score, dates. Notes and per-episode positions never leave. |
| Tracker tokens | OS keychain, or a 0600 file where there is none | Sent only to their own service |
| Kitsu password | Never stored | Sent once to Kitsu over HTTPS |
| Search queries | Recent-search list (local, can be turned off) | Sent to the source site by ani-cli, and to AniList for matching |
| Logs | Local files | Only if the user exports diagnostics and shares the file |
| Downloads | The user's chosen folder | No |

### Network endpoints

Every host Moonreel contacts, why, and what it learns besides the user's IP address.
Settings → Privacy shows the same, in words where a host is not known to the app. It lists
every allowed host, also for features still to come. Nothing else is ever contacted
([01](01-product-scope.md#anti-goals)); a test enforces the list
([15](15-testing.md#network-allow-list)).

| Host | Contacted by | When | Learns |
|---|---|---|---|
| The source site and its video hosts (set by ani-cli; they change when upstream changes) | The engine (curl, run by ani-cli), the player, the download tools | Search, episode list, play, download. Also a test of an engine version: on a click ("Test now", the check of the first-run setup, "Check now", an installation, the newest ani-cli), and behind the user's own use of the source when a new version waits for its test ([12](12-updates.md#the-test-of-a-new-pack)). The timer starts none | Search text, what is watched or downloaded. A test asks for one fixed title, whatever the user watches |
| `graphql.anilist.co` | Moonreel | Home, show pages, matching, library shows with no details yet (at the start, once the first-run notice is accepted, and after an import), tracker sync, Retry of the offline banner | Titles and IDs looked up; with sign-in, list changes |
| `s4.anilist.co` (AniList's image host) | Moonreel | Posters and banners, cached afterwards | Which images |
| `api.aniskip.com` | Moonreel | At the start of a play, unless `playback.skip_times` is off | MAL ID, episode number and the length of the file |
| `myanimelist.net`, `api.myanimelist.net` | Moonreel | Only when connected | List changes |
| `kitsu.app` | Moonreel | Only when connected | List changes |
| `github.com`, `raw.githubusercontent.com`, `codeload.github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com` (the last three are where GitHub redirects downloads) | Moonreel | App update check, engine manifest, pack files, tool downloads, and the newest ani-cli when the user looks for it ([12](12-updates.md#the-escape-hatch)) | That a copy of Moonreel checked for updates |
| Other download hosts (from the signed manifest) | Moonreel | When the user installs a tool, and when a file of an engine pack cannot be had from GitHub. Packs are installed without a click unless automatic engine updates are off. Even then, a pinned pack is downloaded again when its files are missing or damaged, and a signed pack that replaces an untested one is downloaded | That a file was downloaded |
| The mirror host, once one is compiled in | Moonreel | When the primary manifest location fails, and on every click that asks all locations: "Check now", the banner's button, "Install", and a pin taken away | Same as GitHub |
| The user's browser → `anilist.co`, `github.com`, `myanimelist.net` | The browser | Tracker sign-in, when the user opens a show's page there, when they look at the changes of ani-cli on GitHub, when they open the page of a new version from its banner, its dialog or the About page, and from the About page the list of releases, the source of their version, the form for a problem and the rules for it. On GitHub only pages of ani-cli's and of Moonreel's own repository are opened | Whatever the user enters there, and which page was opened |

GitHub sends release files from `release-assets.githubusercontent.com` and source archives from
`codeload.github.com` (seen on 2026-12-27). `objects.githubusercontent.com` was not seen then, but GitHub
still lists it as its own.

Moonreel's own requests send the user agent `Moonreel/<version>`. Requests made by
ani-cli use ani-cli's own user agent. The WebView makes no network requests at all
([03](03-architecture.md#security-model)).

## Terms of the services used

Summarised with the measures in
[08](08-metadata-and-trackers.md#terms-moonreel-must-respect). The short version:

- **AniList:** free for non-commercial use; no bulk collection; no competing list
  service. Moonreel fits, as long as it stays free and caches only what users view.
- **MyAnimeList:** its API agreement forbids use alongside anything infringing and lets
  MAL revoke access at will. Moonreel's use is against the spirit of that clause. MAL sync is
  offered anyway, by decision ([D7](17-decisions.md)); the design assumes
  revocation will happen at some point.
- **Kitsu:** terms not read (its documentation could not be fetched); **check**.
- **AniSkip:** community service; used lightly and optionally.

## Open questions for a lawyer

1. In the publisher's country, is publishing a free tool that automates access to an
   unlicensed streaming site an infringing act by the publisher? Does the Filmspeler
   reasoning reach free software that does not itself contain the scraping code?
2. Does it change anything that the first installer bundles one copy of ani-cli, versus
   downloading it at first run?
3. What should the publisher do, concretely, on receiving a takedown notice or a
   cease-and-desist letter?
4. Is the first-run notice and README disclaimer worded sensibly, and does it help or
   hurt?
5. Does offering MyAnimeList sign-in against its API agreement create liability beyond
   losing API access?
6. Is there any exposure from the download feature that the streaming feature does not
   have?
7. Is a trademark search for "Moonreel" worth doing before release?
8. Are links to `snapshot.debian.org` enough as the corresponding source of the GPL and
   LGPL binaries inside the AppImage, or does the release have to carry the sources?
9. The interface has a layout common among streaming sites (pages across the top, one
   featured show, rows of posters), with its own colours, name, icon and texts. Could a
   likeness of layout to a site whose videos can be played through the app add to the
   publisher's risk, and how much likeness should be stayed clear of?
