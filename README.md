# Moonreel

A desktop client for [ani-cli](https://github.com/pystardust/ani-cli): search, watch, keep
a watchlist and download, without a terminal.

> **Early.** There are no releases yet, so there is nothing to download: you build it
> yourself. It has been built and run on Linux only, and its automatic tests use a made-up
> source.

## What it does

- Searches and lists episodes through an unchanged copy of ani-cli.
- Plays in mpv, VLC, Syncplay or a command of your own. With mpv it remembers where you
  stopped and goes on with the next episode.
- Shows posters and show pages from AniList, and keeps a watchlist and a history.
- Downloads episodes and plays them without a connection.
- Takes over the history of ani-cli.
- Keeps what it records on your computer. No account, no analytics, no crash reports.

Not there yet: a player inside the window, and sync with tracking services.

## What you need

- Linux. The packages need glibc 2.36 or newer, which is that of Debian 12.
- curl.
- With the AppImage: FUSE to start it. It brings WebKitGTK and mpv with it; that mpv also
  needs the system's libraries for JACK, PipeWire, libusb, GMP, VA-API and VDPAU.
- With any other build: WebKitGTK 4.1, and mpv 0.35 or newer. VLC and other players work
  too, with fewer controls.
- For downloads: yt-dlp from 2024 or newer, and ffmpeg 5 or newer.

A package manager installs what a package of Moonreel names. Install the rest with it too:
Moonreel cannot install these for you yet.

## Install

**The packages** (AppImage, `.deb` and `.rpm`) are built in a container. With git, curl and
[Podman](https://podman.io), without root:

```sh
packaging/build-linux.sh ~/moonreel-build
```

It builds what is committed, needs a few gigabytes and leaves the packages in
`~/moonreel-build/out` ([Linux packages](docs/11-platforms-and-packaging.md#linux-packages)).

**The program alone** needs [Rust through rustup](https://rustup.rs), which picks the version
this repository asks for, Node 26, and the packages listed under
[Build](docs/11-platforms-and-packaging.md#build). Then:

```sh
npm ci
npm run engine:fetch
npm run tauri build -- --no-bundle
```

`engine:fetch` downloads the ani-cli script from its own repository and checks that it is
the expected file. The program is then `target/release/moonreel`. Keep it where it
was built: it reads files that lie beside it.

## The first start

1. Choose a language and confirm that you have read what the app is.
2. See which of the programs it needs were found.
3. Wait for the self-test to pass.
4. If you used ani-cli, take over its history.

## Your data

| System  | Data folder                                          |
| ------- | ---------------------------------------------------- |
| Linux   | `~/.local/share/dev.moonreel.client/`                |
| Windows | `%APPDATA%\dev.moonreel.client\`                     |
| macOS   | `~/Library/Application Support/dev.moonreel.client/` |

Moonreel also keeps a cache in your system's cache folder. Downloads go to a `Moonreel`
folder in your videos folder, or where you choose.

Deleting the program leaves your data. To remove the data too, first use Settings →
Advanced → Delete all data. Downloaded files stay.

A build that used folders named `dev.moonreel.app` leaves its data there:
[rename those folders by hand](docs/07-data-and-storage.md#where-things-live) to keep it.

[What goes over the network](docs/13-legal-and-distribution.md#privacy)

## Official channels

Only this repository and, once there are any, its releases. A package from anywhere else is
not from the project.

## Accessibility

Screen reader support depends on the web view of your system; on Linux (WebKitGTK with
Orca) it is the weakest. External players have their own accessibility. Right-to-left
languages are not supported.

## Disclaimer

Moonreel is a graphical front end for ani-cli. It does not host, store or distribute any
video. Streams are found by ani-cli on third-party sites that Moonreel's authors do not
control and are not affiliated with. Whether using such sites is lawful depends on where
you live; you are responsible for how you use this software. Moonreel is not affiliated
with ani-cli, AniList, MyAnimeList, Kitsu or any studio or streaming service. It is free
software under the GPL-3.0-or-later, provided without warranty.

## Reporting a problem

In the app: Settings → About → Report a problem. Attach the diagnostics file (Settings →
Advanced → Export diagnostics) and look through it first. No links to streams or streaming
sites, and no requests for sources. The rules for the project's pages are in
[the legal and distribution document](docs/13-legal-and-distribution.md#the-projects-public-face).

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE).

## Working on Moonreel

The design documents, in reading order, are listed in [docs/README.md](docs/README.md). The
rules for changes are in [AGENTS.md](AGENTS.md).
