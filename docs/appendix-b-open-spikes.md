# Appendix B. Open spikes

These documents were written from reading ani-cli's source, official documentation and
other projects' write-ups. **Nothing in them had been run when they were written.** A spike is a short throwaway
experiment that turns one of those readings into a fact. Each has a question, a way to
answer it, what counts as a pass, and what changes if it fails.

When a spike is done, write the result under it (date, versions, outcome) and correct any
document it contradicts.

**Who runs them.** Most spikes use no network or only public APIs, and whoever builds the
app can run them. Four touch the real source site: the live parts of S1 and S2, S22,
and the last step of S3, which repeats S1 and S2 on Windows. Those are run by hand, or by a builder only on an
explicit request for that run; each is a handful of page loads, done by hand, once. S1, S2 and
S22 were run for Linux on 2026-12-26, S6 on 2026-12-27; the last step of S3 waits for P5.

| ID | Question | Needed before | Risk if wrong |
|---|---|---|---|
| [S1](#s1-bridge-loading) | Does the bridge load ani-cli's functions and call them, in every shell? | P1 | High |
| [S2](#s2-fallback-mode-stand-in) | Does the menu stand-in capture lists and abort cleanly? | P1 | High |
| [S3](#s3-windows-shell-runtime) | Which Git for Windows package is enough, and can it be unpacked in-process? | P5 | Medium |
| [S4](#s4-mpv-control-socket) | Do the mpv socket commands behave as written, across versions and on Windows? | P1 | Medium |
| [S5](#s5-flatpak-mpv-and-iina) | Can Moonreel control Flatpak mpv and IINA through the socket? | P2, P5 | Low |
| [S6](#s6-resuming-a-download-with-a-fresh-link) | Does yt-dlp resume fragments after the link changes? | P3 | Medium |
| [S7](#s7-in-window-player-on-windows) | In-window player on Windows | P6a | Low |
| [S8](#s8-in-window-player-on-linux) | In-window player on Linux | P6b | Medium |
| [S9](#s9-anilist-sign-in) | Does AniList's implicit grant work with a custom-scheme redirect? | P7 | Medium |
| [S10](#s10-in-window-player-on-macos) | In-window player on macOS | P6c | High |
| [S11](#s11-myanimelist-sign-in) | MyAnimeList redirect, token lifetime, list endpoints | P7 | Medium |
| [S12](#s12-kitsu-api) | Is everything written about Kitsu's API true? | P7 | Medium |
| [S13](#s13-curl-impersonate) | Which curl-impersonate build provides the names ani-cli looks for, on each OS? | P4 | Low |
| [S14](#s14-freebsd-build) | Does the app build and start on FreeBSD? | P9 | Low |
| [S15](#s15-keychain-on-steam-deck) | What does the keychain do in Gaming Mode? | P7 | Low |
| [S16](#s16-deep-links-and-single-instance) | Do deep links arrive for AppImage and portable builds? | P7 | Medium |
| [S17](#s17-designmd-tooling) | Does the DESIGN.md linter accept the file, and is its Tailwind export usable? | P1 | Low |
| [S18](#s18-steam-deck-input) | Gamepad input and detection under Gaming Mode | P8 | Medium |
| [S19](#s19-mpv-inside-the-appimage) | Can the AppImage carry a working mpv? | P4 | Medium |
| [S20](#s20-unsigned-macos-build) | Ad-hoc signing, Gatekeeper steps and the updater on macOS | P5 | Medium |
| [S21](#s21-small-api-facts) | AniSkip response shape; AniList token lifetime | P2, P7 | Low |
| [S22](#s22-fallback-mode-facts) | Are the fallback-mode behaviours read from source right? | P1 | High |
| [S23](#s23-end-to-end-driver) | Is `tauri-driver` usable in CI? | P4 | Low |
| [S24](#s24-a-floating-bar-and-artwork) | Does a bar floating over the content leave focus clear, and does a picture behind a long grid scroll evenly? | The top bar | Medium |

---

## S1. Bridge loading

**Reads to confirm** ([04](04-engine-ani-cli.md#how-the-bridge-loads-the-script)):
evaluating the part of the script above `# MAIN` defines the functions without side
effects; setting `miruro_base`, `agent` and `curl_exe` is all the scraping functions need;
`miruro_search`, `miruro_episodes` and `miruro_media` print or set what the reference
listing assumes.

**How:** run the reference bridge against ani-cli 5.2.4 for one search, one episode list
and one resolve, under `dash`, `bash --posix`, `busybox sh`, macOS `/bin/sh` and Git for
Windows `sh.exe`. Then repeat against a fake script.

**Pass:** identical, well-formed protocol output in all five; exit codes as specified for
a renamed function (70) and a missing program (69).

**Also settle:** the weak points noted under the listing (a URL containing `|` or `>`;
what `info` prints to standard output during a call).

**If it fails:** fix the bridge. If loading functions this way cannot be made reliable,
bridge mode is dropped and fallback mode becomes the only mode; then AniList IDs come
only from title matching plus the history-file correction, and
[08](08-metadata-and-trackers.md#matching-a-source-result-to-anilist) carries more
weight.

**Result (2026-12-26): pass with changes, closed for Linux.** The changes are in
[04](04-engine-ani-cli.md#reference-listing). Open: macOS `/bin/sh` and Git for Windows'
`sh.exe` (P5).

**Offline part.** Set-up: the unmodified 5.2.4 script ([pinned file](appendix-a-ani-cli-reference.md#upstream-at-a-glance))
with only its base address pointed at a made-up site on loopback, whose pages were written
from the script's own `sed` expressions; no other network. Shells: dash 0.5.13.5, bash
5.3.20 with `--posix`, BusyBox 1.36.1 on the host (CachyOS); the same three in an Alpine
container where every text tool is BusyBox 1.38.0. The made-up pages cannot show that the
real ones still look like that.

| Point | Answer, the same in all three shells |
|---|---|
| Loading the part above `# MAIN` | Defines the functions, no output, no files left behind |
| `miruro_base`, `agent`, `curl_exe` | Are all the scraping functions need |
| `search`, `episodes`, `links` | Well-formed protocol 1, also for a missing MAL ID, a tab or non-ASCII text in a title, a fractional episode, sub, dub and an empty result |
| Exit 70 | For a renamed function, a missing marker, a missing base address and a changed curl line |
| Exit 69, 64 | For a missing curl or `sort`; for wrong arguments. BusyBox `sh` uses its own applets before `PATH`, so there `sort` is never missing |
| `\|` or `>` in a stream URL | The first listing shifted every field after a `\|`. Fixed by splitting from the right |
| A server name of two words | The first listing kept only the first word. Fixed |
| `info` during a call | The first listing turned it into `R` and `E` records. Fixed; 5.2.4 prints none there |
| A failed request in `links` | Exit 3 like "no sources", with the real reason only on standard error. Now part of the exit code's meaning |
| User agent | Plain curl sends the script's; `curl_firefox135` sends its own |

**Live part,** run once by hand on 2026-12-26: links of one show's
first episode, and for S22 the search and episode list of a second show; 27 requests in all.
The unmodified script ran with `curl_firefox135` (curl-impersonate 8.23.0) under dash,
`bash --posix` and BusyBox 1.36.1. Each request was sent once and its answer recorded; the
other shells, and fallback mode for the first show, read the recording. So "the same" below
means that they read a page the same way, not that the site answers twice alike.

| Point | Seen once, the same in all three shells |
|---|---|
| The listing in 04 | Needed no change. Exit 0, a correct trailer, 8 fields after the tag in every `L` record, nothing left behind in the scratch folder |
| `search` | 24 results, each with an AniList ID, a MAL ID and a title; the show asked for came first |
| `episodes` | 1180 numbers, 1 to 1180 without a gap |
| `links` | Sub 14, dub 11. All HLS, 360p to 2160p, all with a referer, an origin and a subtitle |
| Separate audio | On 8 of the 14 sub links, among them every 2160p one. Every such URL ends in `.m3u8`; the script takes it only from an HLS master playlist, where it is a playlist by definition |
| Subtitle files | Endings `.vtt`, `.srt` and an unknown one of four letters, so the ending does not tell the format |
| Requests of one resolve | The page and one playlist per stream: 9 for sub, 8 for dub. In each, one playlist gave 403 and one ran into the script's 10-second limit. Both streams were left out without a message |
| `links` for episode 99999 | **9 links and exit 0**, with other URLs than episode 1. Neither the site nor the bridge refuses an unknown number, so the engine checks it ([04](04-engine-ani-cli.md#exit-codes)). What those links play is unknown |
| Server names | Mostly short words; one was an opaque word of 47 characters, a different one for sub and dub |

Not seen live: plain curl instead of a curl-impersonate build, a missing dub, a failed page
request, an empty result, a missing MAL ID, `|` or `>` in a URL, a fractional episode, a
stream that is not HLS. No link was played.

## S2. Fallback-mode stand-in

**Reads to confirm:** with standard input not a terminal, ani-cli 5.2.4 uses `rofi` or
`dmenu` from `PATH` as its menu; a list with one entry skips the menu; a stand-in that
records its input and exits non-zero makes the script stop without side effects.

**How:** put the stand-in scripts first on `PATH`, run the script with a query, then with
`-S`, `-e`, `--dub` and `ANI_CLI_PLAYER=debug`, on Linux, macOS and Git Bash. On Git
Bash, check that `command -v rofi` finds an extension-less script with a `#!` line.

**Pass:** search lists and episode lists are captured completely; the debug run prints
the `All links:` block and writes the history line with the `al:` ID to the scratch
history folder.

**If it fails:** on Windows, ship the stand-ins as tiny executables instead of scripts.
If the non-TTY menu rule is not as read, use `ANI_CLI_MENU` or whatever hook the script
really honours, and correct [04](04-engine-ani-cli.md#the-menu-stand-in).

**Result (2026-12-26): pass with changes, closed for Linux.** Two corrections are in
[04](04-engine-ani-cli.md#fallback-mode). Open: macOS and Git Bash (P5).

**Offline part,** with the set-up and shells of [S1](#s1-bridge-loading):

| Point | Answer, the same in all three shells |
|---|---|
| Non-TTY menu rule | `rofi` from `PATH` is used, and the stand-in wins over a real `rofi` or `dmenu` further back |
| Search and episode lists | Captured completely, first line the prompt |
| A list with one entry | Skips the menu: one show goes on to its episodes, one show with one episode is resolved |
| The stand-in's exit 1 | Ends the run with `Invalid anime selection` or `Invalid episode selection`, exit 1 |
| `-S`, `-e`, `--dub` with `ANI_CLI_PLAYER=debug` | Print the `All links:` block as described, exit 0, and write `<episode>\tal:<id>\t<title>` |
| Files | Only the capture and `ani-hsts`, both in the scratch folder |
| Without the stand-ins | Every run stops with `Program fzf not found`, also with `-S` and `-e` |
| A query word `-U` as its own argument | Reached the self-updater. As part of one argument it is searched for |

**Live part,** in the recorded run described under [S1](#s1-bridge-loading): both lists were
captured completely, and the debug run printed the `All links:` block, exited 0 and wrote the
history line, for sub and for dub. Titles and their order, episode numbers, links and the
history line's AniList ID and title were the same as in bridge mode. Only the capture and
`ani-hsts` were written. Since fallback mode read the bridge's recorded answers, the run says
nothing about how often the order of results changes between two searches.

## S3. Windows shell runtime

**Questions:** does "MinGit" contain `sh`, `sed`, `grep`, `cut`, `tr`, `sort`, `head`,
`tail`, `wc`, `nl`, `curl` (everything in
[04](04-engine-ani-cli.md#what-the-script-needs)), or is the full portable build needed?
Can a Rust 7-Zip library unpack the portable build's self-extracting archive? Does
BusyBox for Windows run the bridge and the script correctly (it would be a much smaller
download)?

**Pass:** one package identified, with its size and checksum source, that runs S1 and S2
on a clean Windows 10 and Windows 11 without Git installed.

**If it fails:** run the official self-extractor with its silent flags; or bundle the
runtime in the installer.

## S4. mpv control socket

**Confirm** ([05](05-player.md#protocol)): setting per-file options as properties before
`loadfile` works on the oldest supported mpv and the newest (the `loadfile` argument list
changed between versions, which is why the documents avoid passing options through it);
`audio-files`, `sub-files` and `http-header-fields` accept JSON arrays; `keybind` plus
`script-message` reaches the client as a `client-message` event; `show-text` and writing
`chapter-list` work; the named-pipe path form works on Windows; which mpv version is the
real minimum.

**Pass:** a 50-line test client plays a stream with a referer, separate audio and a
subtitle file on Linux, Windows and macOS.

**If it fails:** pass per-file options as command-line options by restarting mpv per
episode (slower, always works).

**Result (2026-12-26): Linux closed; Windows and macOS at the start of P5.**
Passed with the changes now in [05](05-player.md#protocol); no restart per episode is
needed.

Versions: mpv 0.42.0 on the host (CachyOS, FFmpeg 9.1); 0.34.1 (Ubuntu 22.04), 0.35.1
(Debian 12), 0.37.0 (Ubuntu 24.04) and 0.40.0 (Debian 13) in containers with
`--network=none`. A throwaway Node client started
`mpv --idle=yes --force-window=immediate --keep-open=no --no-terminal --vo=null --ao=null
--config-dir=<scratch> --input-ipc-server=<socket>` and served ffmpeg-made clips (HLS
video, separate audio, a WebVTT subtitle) from a local server that logged request headers.

| Point | Answer, the same on every version unless it says otherwise |
|---|---|
| Options as properties before `loadfile` | Work. Referer and Origin reach the playlist, the segments, the audio and the subtitle |
| JSON arrays for `audio-files`, `sub-files`, `http-header-fields` | Accepted; URLs holding `,`, `:` and `;` arrive whole |
| What carries into the next file | All of `referrer`, `http-header-fields`, `audio-files`, `sub-files`, `force-media-title`, `start`, plus `pause`, `speed`, `aid` and `sid`. Writing the values read at connect clears them |
| `demuxer-lavf-format` | On 0.34.1, 0.35.1 and 0.37.0 it breaks every later load if it was ever written as a property: after `hls`, writing `""` (also with `set` or `options/`) does not unset it, and after writing `""`, the value a `loadfile` option restores is that same broken string. As an `options` entry of a `loadfile` with named arguments, and never written otherwise, it works and is undone on all five |
| Forced `hls` with a separate file | An HLS audio playlist loads; a plain audio file or a subtitle file is dropped silently |
| `start` or a seek after loading | Both land. `start` skips the segments in between, which the seek had already requested |
| A position saved by watch later | Beats `start` (resumed at 15 s when 5 s was asked); `resume-playback=no` stops that |
| Removing a `keybind` | No way: binding `ignore` or `""` over it silences the key and hides the user's binding. An input section (`define-section`, `enable-section`, then empty contents) restores it, and two sections come and go independently. Later: binding the command that `input-bindings` gave before works as well, without the deprecated sections, for a user's, a built-in and an unbound key (0.35.1, 0.42.0) |
| `keypress` | Delivers `client-message` with `args` `["moonreel", "skip"]`; `N` also triggers a `Shift+n` binding |
| `show-text`, `chapter-list`, `observe_property` for the 11 names | All accepted. The next file starts with no chapters |
| Order of events around a seek (0.42.0) | `seek`, then `time-pos` with the new position, then `playback-restart`, both while playing and while paused |
| Errors | A missing file gives `end-file` with reason `error`, `file_error` `loading failed` |
| Minimum version | 0.35 stays. 0.34.1 passed too, except that `start` put the HLS clip at 25 s when 10 s or 20 s was asked (also without the socket); nothing older was tried |

Added when the back end was built, with 0.35.1 and 0.42.0:

| Point | Answer |
|---|---|
| A server that answers 404 or 403 or drops the connection halfway, plain file and HLS | `end-file` with reason `eof` and no error, 18 to 20 s before the end of a 40-second clip. A real end comes 0.02 to 0.08 s before it. The rule is in [05](05-player.md#when-a-stream-dies-mid-play) |
| A server that stops sending without closing | `paused-for-cache` stays true; no end within 45 s, longer was not tried |
| The answer to `loadfile` | Carries `playlist_entry_id`, as do `start-file` and `end-file` |
| `force-window=no`, then `stop` | Closes the window and keeps the process. On 0.35.1 not when nothing was playing any more |
| `${…}` in an array or named command | Not expanded |
| A real window (0.42.0, Wayland) | Opens, shows the title and the countdown, and goes after `stop` |

Not tested: Windows named pipes, macOS, Flatpak mpv and IINA ([S5](#s5-flatpak-mpv-and-iina)), real
streams from the source and hardware decoding.

## S5. Flatpak mpv and IINA

**Confirm:** `flatpak run --filesystem=xdg-run/moonreel io.mpv.Mpv --input-ipc-server=…`
creates a socket Moonreel can open; `iina-cli` accepts `--mpv-input-ipc-server` and the
`--mpv-` option prefix, and `--keep-running` behaves as assumed.

**If it fails:** those players become launch-only.

### Result, Flatpak half: 2026-12-27, passes

CachyOS, Flatpak 1.18.6, `io.mpv.Mpv` 0.42.0 from Flathub (user installation), with no window
and clips served from loopback. The app's permissions as installed include `network`,
`filesystems=xdg-run/pipewire-0:ro;/tmp;host:ro;…`. The IINA half waits for a Mac.

| Point | Answer |
|---|---|
| Socket in a passed runtime folder | Connected; mode 600 in a 700 folder. Properties, `loadfile`, `keybind`, `keypress` and `quit` work |
| Referer, Origin, separate audio, subtitle | Reach the server on all three requests |
| Folder not passed, or missing before the start, or under the home folder | `Could not bind IPC socket`, and mpv **keeps running** |
| `--filesystem=<absolute path>` | Works for a folder under `~/.cache` and one under `$XDG_RUNTIME_DIR`, so one rule covers both places a socket can be |
| Files the sandbox reads | `~/.cache`, `/tmp` and the passed folder. Not the rest of the runtime folder |
| `--input-conf=<file under ~/.cache>` | Read. Moonreel writes no input file |
| Configuration folder | `~/.var/app/io.mpv.Mpv/config/mpv` |
| The `pid` property | The pid inside the sandbox, not the host's |
| `SIGTERM` or `SIGKILL` to the process group | `bwrap`, `bwrap` and `mpv` all end |
| The same to `flatpak run` alone | The sandbox **runs on** and its socket answers |
| A file on the command line, no socket | Plays and ends by itself at the end, with referer and Origin |
| Exit codes | mpv's own, through `flatpak run` |
| `flatpak run io.mpv.Mpv --version` with `PATH` and `HOME` alone | Works, exit 0 in 52 ms. Without the app installed: exit 1, nothing is asked |

`flatpak ps` went on listing instances after their processes were gone: it cannot say whether
mpv runs. Not tested: a real window and sound output, hardware decoding, a system-wide
installation, user overrides that take `host:ro` or `network` away, a cold start after a reboot.

## S6. Resuming a download with a fresh link

**Confirm** ([06](06-downloads.md#4-download)): after terminating yt-dlp mid-download
and resolving a new (differently signed) URL, running the same command in the same
folder continues from the fragments already on disk.

**How:** a long HLS stream; kill at 40 %; resolve again; rerun; compare time and bytes.

**Result (2026-12-27): pass with changes, closed for Linux.** yt-dlp 2026.12.12 (a distribution's
package), ffmpeg n9.1, everything served from loopback: a stream of 600 s in 150 segments under two
addresses, of which the first answered 403 from the stop on. The changes are in
[06](06-downloads.md#resuming).

| Point | Answer |
|---|---|
| Stopped at 40 % with SIGTERM or SIGKILL, then the second address | Goes on at segment 60. 75.6 MB fetched instead of 127.7 MB, and the decoded picture is the same as that of an unbroken run |
| The same stream cut into 100 segments behind the second address | **Exit code 0 and a broken file** of 480 s or 476 s |
| Stopped after 5 of 10 segments, then a playlist of 3 | **Exit code 0** without a fetch and without a progress line. Only "Total fragments: 3" tells |
| AES-128, without pycryptodomex | Told where ffmpeg is, yt-dlp hands the stream on and prints no progress. Not told, it says that it decrypts slowly, which is where Moonreel's own ffmpeg takes over, also through an `http://` proxy. The words by which it is known were seen in this version only; they are matched without regard to case |
| `video.mp4.part` without `video.mp4.ytdl` | **Exit code 0**, and the whole stream behind the old bytes |
| Stopped while yt-dlp changes the container | The next run says "already downloaded" and does not repeat that step |
| A single file | Goes on with a `Range` request, same result |
| `--limit-rate 500K` with 1, 4 and 8 connections | 474, 1983 and 3964 KiB/s: it counts for each connection |
| `-P` with `$HOME` in the folder's name | Written somewhere else. The working directory is taken as it is |
| `all_proxy` | yt-dlp uses http, socks5 and socks5h. ffmpeg **ignores it and connects directly**; it takes `http_proxy` alone, and only `http://` |
| One segment that is refused | yt-dlp: exit code 1 after 10 tries. ffmpeg: **exit code 0** and a hole of 4 s, with a warning only |
| ffmpeg after SIGTERM | `progress=end`, exit code 255 and a playable file that is too short. While it hung on a segment it took a second SIGTERM |
| Disk full; folder not writable | yt-dlp: 1, with `[Errno 28]` or `[Errno 13]` in its text. ffmpeg: 228 and 243 |
| Output of both | Holds the full address |

The driver was then run with both real tools ([15](15-testing.md#downloads)): stopped halfway,
resumed, and the result decoded without an error. Not tested: the packaged yt-dlp, which is two
processes (its place is taken by a stand-in in the tests), Windows and macOS, real hosts, other
encryption than AES-128, fragmented-MP4 playlists, ffmpeg 5 to 8 (their libraries hold the warning
about a segment that is missing), and whether two servers cut an episode the same way.

## S7. In-window player on Windows

**Confirm** ([05](05-player.md#per-platform)): libmpv with `wid` draws in a child window
below a transparent WebView2 in Tauri 2; mouse and keyboard reach the page; resize,
fullscreen, display scaling, a second monitor and minimise all behave; the mini player is
a resize, not a recreate.

## S8. In-window player on Linux

**Confirm:** the GTK overlay arrangement works under X11, Wayland (GNOME and KDE) and
gamescope, on Intel, AMD and Nvidia drivers; and each reported problem in
[05](05-player.md#per-platform) has a working answer.

**If it fails on some setups:** the start-up check reports `init_failed` there and the
external player is used. That is an acceptable outcome.

## S9. AniList sign-in

**Confirm** ([08](08-metadata-and-trackers.md#service-details)): AniList accepts a
custom-scheme redirect URI for a client; the implicit grant's token arrives in the URL
fragment and survives the OS's deep-link hand-off on each OS; otherwise the "pin" style
redirect and paste field work.

**If it fails:** paste field only. Still acceptable.

## S10. In-window player on macOS

**Confirm:** libmpv's render API can draw into a layer placed under a `WKWebView` with a
transparent background inside a Tauri 2 window, on Apple Silicon and Intel, with correct
colour, frame pacing and fullscreen.

**If it fails:** macOS ships without an in-window player
([16](16-roadmap.md#p6-in-window-player-l-in-three-independent-parts)).

## S11. MyAnimeList sign-in

**Confirm:** MAL accepts `moonreel://auth/mal` as a registered redirect; a client
registered without a secret can exchange the code; real token lifetimes; the list
endpoints and field names written from memory in
[08](08-metadata-and-trackers.md#service-details).

**If a custom scheme is refused:** use a loopback redirect
(`http://127.0.0.1:<port>/callback`): the host listens on a random free port for one
request during sign-in, with the same `state` check. The port must then be fixed or
registered as MAL requires.

## S12. Kitsu API

Everything about Kitsu in [08](08-metadata-and-trackers.md#service-details) is from
memory: host name, password grant, whether a client ID is required, endpoints, field
names, the mappings lookup, rate limits, and its terms of use. Read the current
documentation and make one real call of each kind on a test account.

**If the password grant is gone or forbidden for third parties:** Kitsu is dropped from
1.0 (it is already first in the cut order after the optional integrations).

## S13. curl-impersonate

**Confirm:** which project and release ships executables (or wrapper scripts) named
`curl_firefox135`, `curl_chrome136`, `curl_chrome116`, `curl_ff117` for Linux, macOS and
Windows; whether the Windows build's wrappers are found by `command -v` under Git Bash;
licence and checksums.

**Result (2026-12-27): answered for Linux; Windows and macOS are open.** By reading the
archives, without running them against any site.

- The project is `lexiforest/curl-impersonate` (MIT), a fork that is kept up; the original had
  its last release in March 2024. Version 2.4.2 is pinned for x86-64 and arm64.
- Three of the four names are there: `curl_firefox135`, `curl_chrome136` and `curl_chrome116`.
  `curl_ff117` is not. The script takes the first name it finds, so nothing is lost.
- They are `sh` scripts that start the program beside them. A link to one from another folder
  does not work, so the real folder goes on `PATH`.
- Its answer to `--version` is the version of curl, not of the release.
- It looks for certificates in `/etc/ssl/certs/ca-certificates.crt`. Where that is missing, as on
  openSUSE, the engine gets `CURL_CA_BUNDLE` ([04](04-engine-ani-cli.md#environment)). That this
  helps there is read from its source and not tried.
- There are archives for Windows and macOS. Whether Git Bash finds the scripts of the one for Windows
  is not known.

**If Windows has no usable build:** the Cloudflare error on Windows offers no install
button and says so.

## S14. FreeBSD build

Build and start the app on FreeBSD with WebKitGTK from ports. Record the package list.
No further commitment ([D4](17-decisions.md)).

## S15. Keychain on Steam Deck

In Gaming Mode and Desktop Mode: is a Secret Service available to an AppImage? Does the
`keyring` crate fail fast or hang when none is? Confirm the file fallback and the
move-back on next start ([07](07-data-and-storage.md#secrets)).

## S16. Deep links and single instance

**Confirm:** a `moonreel://` link opened by the browser starts or focuses the app and
delivers the full URL (including a `#fragment`) on Windows (installer and portable),
macOS, and Linux (packages and AppImage with the self-written desktop file); the
single-instance plugin forwards it to the running app.

**If fragments are dropped somewhere:** AniList uses the paste field on that platform.

## S17. DESIGN.md tooling

Run the DESIGN.md linter on [`DESIGN.md`](../DESIGN.md) and its Tailwind export
([18](18-design-workflow.md)). The format is an alpha; the file was written from the
specification without running the tool (nothing was installed while writing these
documents). The tool is published on npm as `@google/design.md` (0.5.0 on 2026-12-25). Its package
states no licence (the repository's is Apache-2.0), so the npm licence check needs a
recorded exception for it.

**If the linter rejects parts of it:** adjust the file to the tool, or keep the file as
written and generate the theme with a small script of the project's own. The tokens and
rules do not change either way.

**Result (2026-12-26): closed. The linter is used, the exporter is not.**

Versions: `@google/design.md` 0.5.0, Node 24.24.0, Linux. Run on a copy of `DESIGN.md`
in a scratch folder:

```bash
npm install --ignore-scripts @google/design.md@0.5.0
npx --no-install design.md lint DESIGN.md
npx --no-install design.md export --format css-tailwind DESIGN.md
```

- **Lint passes:** exit 0, no errors, 40 warnings. The `light` colour group and the
  `motion` block are accepted. 37 warnings are colour tokens that no component token
  references, one is the absent `primary` colour, and two report a 1.00:1 contrast for
  `accent` on `accent-subtle` because the tool does not blend the alpha value. Contrast
  stays the job of `design:contrast`.
- **The Tailwind export does not fit** the CSS in
  [18](18-design-workflow.md#the-generated-theme): sizes are in px; line heights are
  separate `--leading-*` variables instead of being paired with `--text-*`; light colours
  become `--color-light-*` inside `@theme`, with no `[data-theme="light"]` block; there
  are no durations, easings, shadows, or controller and reduced-motion blocks; and it adds
  `--spacing-*` variables that the theme must not have.

So `design:export` is the project's own `scripts/design-export.mjs`.

## S18. Steam Deck input

**Confirm:** `gilrs` sees Steam Input's virtual gamepad for a non-Steam game in Gaming
Mode; which environment variables identify Gaming Mode; the window gets focus and the
right size under gamescope; what the Steam button chords do to the app; and that gamepad
events still reach Moonreel while an external mpv window is in front (controller remote,
[14](14-i18n-and-accessibility.md#input-modes)).

**If `gilrs` sees nothing:** ship a Steam Input layout that sends keyboard keys, since
the keyboard path covers every action.

## S19. mpv inside the AppImage

**Confirm** (design decision G21): an `mpv` executable and its libraries can be added to
Tauri's AppImage and run on a distribution older and newer than the build image,
including a Steam Deck; resulting size; hardware decoding still works.

**If it fails:** the AppImage offers a managed mpv download instead (a build must then be
found and pinned), or relies on Flatpak mpv on the Deck.

### Result: 2026-12-27, passes on Linux, the Steam Deck not tried

The AppImage built in the Debian 12 image, with mpv 0.35.1 and its FFmpeg. A test clip
(H.264 and AAC) served as the file to play. An older distribution than the build image is
not possible: its glibc 2.36 is the floor.

| Point | Answer |
|---|---|
| Newer distributions | Debian 13, Ubuntu 24.04 and Fedora 45 (containers with a desktop's libraries) and CachyOS: no library missing, mpv starts and plays the clip |
| Size | 155 MiB, 496 MB unpacked. What only mpv needs is 114 libraries, about 155 MB unpacked and 52 MB compressed on their own |
| Hardware decoding | AMD graphics, `--hwdec=vaapi-copy`: works with the system's `libva` |
| The same with the build image's `libva` inside | `vaapiInitialize` fails and mpv decodes in software. So `libva` and `libvdpau` are left out |
| Mounting and drawing | The image mounts through FUSE, and `--vo=gpu` draws the clip with the system's Mesa on a virtual display |
| Sound | `--ao=pipewire` lists the PipeWire, PulseAudio and ALSA devices |
| What the AppImage's start script exports | All of it is taken out again of what a player gets |
| What a bare system must have | For mpv also JACK, PipeWire, libusb, GMP, `libva` and `libvdpau`, which the containers had installed. On Debian 13, `libgpg-error0` and `libcom-err2` too |
| The app itself | With a virtual display and no network: it starts, installs the bundled pack and reaches "engine ready", and WebKit's processes run from the image |

Not tested: a Steam Deck, Intel and NVIDIA graphics, a real window or sound output, and the
running app finding the mpv of the image (the lookup is covered by the tests of
`crates/tools`).

## S20. Unsigned macOS build

**Confirm:** an ad-hoc signed universal app opens after the documented Gatekeeper steps
on the current macOS; the in-app updater can replace an ad-hoc signed app; managed tools
downloaded by the app run without quarantine prompts.

## S21. Small API facts

- AniSkip: one live call to confirm the response field names in
  [08](08-metadata-and-trackers.md#aniskip).
- AniList: the access-token lifetime, and that `id_in` returns adult-flagged entries
  when no `isAdult` filter is given (Moonreel relies on reading the flag to hide them).

**Result (2026-12-26): AniSkip and `id_in` pass; the token lifetime is still open.** One
request to each service, by hand:

| Point | Answer |
|---|---|
| AniSkip response | `/v2/skip-times/5114/1` with the five types and `episodeLength=0` answered 200 with `found`, `results` (`interval.startTime`, `interval.endTime`, `skipType`, `skipId`, `episodeLength`), `message` and `statusCode` |
| `id_in` without an `isAdult` filter | Returns adult-flagged entries: 197 entries for 200 IDs, 10 of them flagged |
| AniList rate limit | `X-RateLimit-Limit` was 30. `X-RateLimit-Remaining` was 26 after that one request, which held four aliased pages: each alias may count as a request. Seen once |

## S22. Fallback-mode facts

A single careful run of the real script to confirm what was read from source
([appendix A](appendix-a-ani-cli-reference.md)): the exact text and order of the debug
player's output; that the history line is written on a debug run; behaviour when a
search has exactly one result; behaviour of `-S` beyond the result count; every error
message in [04](04-engine-ani-cli.md#mapping-upstream-messages) character for character.

This run touches the real source site a handful of times and is done once, by hand.

**Result (2026-12-26): pass, closed for Linux.** From the recorded run described under
[S1](#s1-bridge-loading), so each point was seen once:

| Point | Answer, the same in all three shells |
|---|---|
| Debug output | Text and order as read: `All links:`, `Selected link:`, `Audio:`, `Subtitles:`. Two coloured `info` lines come before it on standard output. The selected link was the first of the list. Standard error was empty, although two streams had been dropped |
| History line on a debug run | Written: `1\tal:<AniList id>\t<title>`, with the ID and title of the search result |
| Exactly one result | No search menu; the script went on to `Select episode: ` with 22 episodes. The title appears nowhere in that run |
| `-S` beyond the count | `Invalid anime selection`, exit 1, after the search request only |
| Requests of one resolve | 11 for sub, 10 for dub: search, episode list, page, one playlist per stream |

Only `Invalid anime selection` and `Invalid episode selection` were seen live. The proof for
the text of all messages is the comparison with the pinned script, character for character;
two of them cannot appear in Moonreel's runs
([04](04-engine-ani-cli.md#mapping-upstream-messages)). Not seen live: a show with exactly
one episode, which the made-up site of S1 covered.

## S23. End-to-end driver

Start the built app under `tauri-driver` on a Linux CI runner with a virtual display and
on a Windows runner; run one flow ten times.

**If it is flaky:** end-to-end flows become scripted manual checks
([15](15-testing.md#end-to-end)).

## S24. A floating bar and artwork

In the Linux WebView: does `scroll-padding-top` on the scroller keep a focused control clear
of a bar that floats over it (Shift+Tab upwards, `scrollIntoView` with `start` and
`nearest`, `focus()`), and does a long grid scroll evenly over a still picture under the
wash of [`DESIGN.md`](../DESIGN.md#colors)?

**If focus is not kept clear:** the bar stands above the content and takes its own room,
with the same look.

**Result (2026-12-27): pass, for Linux.** Versions: WebKitGTK 2.54.6, a debug build with the
`e2e` feature, KWin's virtual output off the screen, a window of 1280×800 at scale 1. The
page was made in the running app through WebKitWebDriver; nothing of it is in the app.

**Focus.** A full-height scroller, a fixed bar over its upper 56 px, and 64 px of top
padding. Each case was tried with 40 px rows and with 222 px cards.

| Case | With `scroll-padding-top: 64px` | Without |
|---|---|---|
| Shift+Tab through 60 rows and 120 cards, upwards | never under the bar | under it in 11 of 59 and 70 of 119 steps |
| Shift+Tab or `focus()` onto one partly or wholly behind the bar | brought clear | stays covered |
| `scrollIntoView` with `start`, or with `nearest` from above | stops below the bar | stops behind it |

WebKit centres what was out of sight, and puts what was partly hidden just at the padding.
The padding has to be more than the bar's lower edge by at least the focus ring and its
offset (4 px, 5 px in controller mode); 8 px was used. So the bar floats.

**Scrolling.** 400 cards with pictures, scrolled by 24 px in each of 240 frames, five passes
of each arrangement. The median frame took 16 or 17 ms in all of them.

| The picture under the wash | Frames over 25 ms, of 1200 | Longest frame |
|---|---|---|
| none | 0 | 18 ms |
| in the page, scrolling with it | 0 | 18 ms |
| behind the scroller, staying still | 6, five of them in one pass | 51 ms |

So the layer has no steady cost here. The still one was now and then late, for a reason not
found, and the picture therefore scrolls with the page
([`DESIGN.md`](../DESIGN.md#using-colour)).

**The bars as built** were tried the same way on the same day, with Tab and Shift+Tab over Home,
Browse and Settings: 341 steps, none closer to the bars than 73 px, and a card 20 to 330 px behind
them was brought clear by `focus()` each time.

**Not shown by this trial:** how fast it is on real hardware. An off-screen output has no
display to keep pace with, and WebKit does not tell whether a GPU drew the frames. Not tried:
a Steam Deck, pictures decoded while scrolling, scrolling by wheel or touch, and the
WebViews of Windows and macOS.
