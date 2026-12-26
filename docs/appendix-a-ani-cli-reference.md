# Appendix A. ani-cli reference

Facts about ani-cli that Moonreel's design relies on. Everything here was read from the
upstream repository on **2026-12-25** unless marked otherwise. Line numbers refer to the
file `ani-cli` at version **5.2.4** (branch `master`, last push 2026-12-15). The names, hooks
and messages that [04](04-engine-ani-cli.md) uses were compared with the pinned file again on
2026-12-26. "Live run" means the one recorded run of that day
([S1](appendix-b-open-spikes.md#s1-bridge-loading),
[S22](appendix-b-open-spikes.md#s22-fallback-mode-facts)).

When a new upstream version arrives, re-check this appendix first; every "line N"
reference is a dependency.

## Upstream at a glance

| | |
|---|---|
| Repository | `github.com/pystardust/ani-cli` (about 14,300 stars, not archived) |
| Licence | GPL-3.0; the script's footer says "version 3 … or (at your option) any later version" |
| Latest tag | v5.2 (2026-11-25); the script reports `version_number="5.2.4"` |
| Pinned file | Commit `61606c9c73ef8bdee47fc35f47545d5e94914e48` (2026-12-15), the only one whose script says 5.2.4 (no tag exists for it); 34,145 bytes; SHA-256 `5b53e84d811014e90d8990d496079a8987f845ad929d1f45313504ed32cf2275` |
| Form | One file, POSIX `sh`, 718 lines |
| Source site | One provider only, keyed `miruro` in the script (its base URL is the `miruro_base` assignment on line 486; deliberately not repeated here) |
| How it scrapes | Parses JavaScript-object text embedded in the site's HTML with `sed` and `grep` (lines 152–264). No JSON API. |
| Machine-readable mode | None. Issue #1605 "ani-cli as API" was closed as not planned on 2026-02-28; the lead maintainer wrote that a JSON API is "way out of scope" and pointed to `-e` and `ANI_CLI_PLAYER=debug`. |

### Provider history in 2026

Taken from the commit log of the script file.

| Date | Change |
|---|---|
| 2026-04-06 to 2026-07-23 | Five fixes to the allanime source (request method, decryption keys, a new provider) |
| 2026-08-01 (v5.0) | Switched to anidb |
| 2026-09-11 (v5.1) | Switched to hianime |
| 2026-11-25 (v5.2) | Switched to the `miruro` provider |

Three source switches in four months. Internal function names changed with each (for
example `hianime_curl` became `miruro_curl`).

### Cloudflare

`miruro_curl` detects a challenge page by the text `<title>Just a moment` and dies with
`Blocked by cloudflare. Try installing curl-impersonate`, or only `Blocked by cloudflare.`
when it already uses such a build (lines 168–171). The curl binary
is the first found of `curl_firefox135`, `curl_chrome136`, `curl_chrome116`, `curl_ff117`,
`curl` (line 496). Requests use `--max-time 10` and a fixed desktop Chrome user agent
(line 487); a curl-impersonate build overrides that with its own browser's user agent
(seen with `curl_firefox135`).

## Platforms upstream supports (README)

- **Tier 1:** Linux, macOS, Android (Termux).
- **Tier 2:** Windows (Git Bash, installed through scoop; Windows Terminal recommended),
  WSL (the player must be installed on the Windows side), iOS (iSH plus VLC), Steam Deck,
  FreeBSD, NetBSD, Ubuntu Touch (through nix).
- **Packages:** Debian 13 (`apt`), Fedora (copr), AUR (`ani-cli`, `ani-cli-git`), Gentoo
  GURU, openSUSE (copr), a Homebrew tap, MacPorts, Termux, scoop.

## Dependencies (README and script)

| Program | Used for |
|---|---|
| `grep`, `sed`, `curl` | Scraping |
| `fzf` (or rofi, dmenu) | Menus |
| `mpv`; `iina` on macOS; `vlc` optional | Playback |
| `yt-dlp` | Downloading (preferred) |
| `ffmpeg` | Download fallback and subtitle muxing |
| `patch` | Self-update (`-U`) |
| `ani-skip` | Optional intro skipping, mpv only; the README warns it does not seem to work on Windows |

aria2c is **not** used any more. `tput` is called for cursor handling; its failures are
harmless.

## Flags

| Flag | Effect |
|---|---|
| `-c`, `--continue` | Continue from history |
| `-d`, `--download` | Download instead of playing |
| `-D`, `--delete` | Empty the history file |
| `-l`, `--logview` | Show logged episodes (journalctl on Linux, `log show` on macOS) |
| `-s`, `--syncplay` | Play through Syncplay |
| `-S`, `--select-nth <n>` | Select the nth search result without a menu |
| `-q`, `--quality <q>` | `best`, `worst` or a string such as `1080` |
| `-v`, `--vlc` | Use VLC |
| `-V`, `--version`; `-h`, `--help` | |
| `-e`, `--episode`, `-r`, `--range <x>` | Episode or range: `5`, `5-6`, `"5 6"`, `-1` for the last |
| `--dub` | Dubbed version |
| `--rofi`, `--dmenu` | Menu program |
| `--skip` | Use ani-skip |
| `--no-detach` | Keep mpv attached to the terminal |
| `--exit-after-play` | Exit with the player's exit code (implies `--no-detach`) |
| `-N`, `--nextep-countdown` | Show time until the next episode (scrapes animeschedule.net) |
| `-U`, `--update` | Patch the script to the latest upstream |

The commit log mentions an `--exact` flag (2026-10-04), but in 5.2.4 only the environment
variable `ANI_CLI_EXACT` exists; the argument parser has no case for the flag.

## Environment variables

`ANI_CLI_MODE` (`sub` or `dub`), `ANI_CLI_DOWNLOAD_DIR`, `ANI_CLI_TMP_DIR`, `ANI_CLI_LOG`,
`ANI_CLI_QUALITY`, `ANI_CLI_EXACT`, `ANI_CLI_PLAYER`, `ANI_CLI_PLAYER_FLAGS`,
`ANI_CLI_NO_DETACH`, `ANI_CLI_EXIT_AFTER_PLAY`, `ANI_CLI_SKIP_INTRO`, `ANI_CLI_MENU`,
`ANI_CLI_MENU_FLAGS`, `ANI_CLI_HIST_DIR`, `ANI_CLI_DEFAULT_SOURCE`, `ANI_CLI_BRANCH`
(lines 489–530).

## Players (lines 403–452, 498–509, 534–551)

Default by OS: Linux tries `mpv`, then Flatpak `io.mpv.Mpv`, then `vlc`; macOS tries
`iina`, then `mpv`, then `vlc`; Windows and WSL use `mpv.exe`; Android uses mpv-android
through `am start`; iOS prints a `vlc://` link.

Other values of `ANI_CLI_PLAYER`: `syncplay`, `catt` (Chromecast), `download`, `debug`.
The script dispatches on a **substring** of the player name: `*mpv*`, `*iina*`, `*vlc*`,
`*yncpla*`. Any other name receives only `$ANI_CLI_PLAYER_FLAGS "<url>"`.

Arguments passed to each player (these are what Moonreel reproduces):

| Player | Arguments |
|---|---|
| mpv | `--referrer=<referer>`, `--http-header-fields=Origin: <origin>` (if an origin exists), `--demuxer-lavf-format=hls` (only when the stream is HLS **and** there is no subtitle URL), `--audio-file=<audio url>`, `--sub-file=<subtitle url>`, ani-skip's flags, `--force-media-title=<title> Episode <n>`, then the URL |
| IINA | The same with an `--mpv-` prefix (`--mpv-referrer=`, `--mpv-http-header-fields=`, `--mpv-audio-files=`, `--mpv-sub-files=`, `--mpv-force-media-title=`), plus `--no-stdin`, and `--keep-running` unless an IINA process already exists. Colons inside the audio and subtitle URLs are escaped as `\:`. |
| VLC | `--http-referrer=<referer>`, `--play-and-exit`, `--meta-title=<title> Episode <n>`, the URL, then `:input-slave=<subtitle url>#<audio url>` (either part may be missing) |
| Syncplay | `syncplay <url> -- <the mpv arguments above>` |
| catt | `catt cast <url>` |

## History (lines 337–367, 524–527)

- File: `${ANI_CLI_HIST_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/ani-cli}/ani-hsts`.
- Format: one line per show, tab-separated: `<last episode>\tal:<AniList id>\t<title>`.
  Older lines may hold provider IDs in the second field; the script rewrites them to the
  AniList form when it next writes.
- Written after every play, **including** `debug` and `download` runs (line 450).
- `-c` re-searches each title on the source and offers the next unwatched episode.

## What another program can drive

None of this is a documented contract.

1. **`ANI_CLI_PLAYER=debug`** (line 414) prints, then the script exits 0:

   ```
   All links:
   <quality> <server> ><url>|<referer>|<origin>|<hls 0/1>|<audio url>|<subtitle url>
   …
   Selected link:
   <url>
   Audio:
   <url or empty>
   Subtitles:
   <url or empty>
   ```

   The live run printed exactly this. Coloured `info` lines come before it on standard
   output (`Checking dependencies...`, `miruro links fetched`). The line format changed with
   past provider switches (older versions printed `<quality> ><url>` only).

2. **`-S <n>` and `-e <episode>`** make the run non-interactive. The script still insists on
   a menu program (line 609): without `rofi` or `dmenu` on `PATH` it stops with
   `Program fzf not found. Please install it.` An `-S` beyond the number of results ends with
   `Invalid anime selection` and exit 1 (live run).

3. **Menu hook** (lines 9–16): for any `ANI_CLI_MENU` value other than `fzf`, `rofi` or
   `dmenu`, the script runs `<program> <extra flags> "<prompt>"` with the choices on
   standard input and reads the selection from standard output.
   - Search results reach the menu as `<n> <title>`; the IDs are cut away (line 26).
   - Episodes reach it as one number per line.
   - **Trap 1:** when standard input is not a terminal, the script overrides the menu
     with `dmenu` and then `rofi` if either exists on `PATH` (lines 519–522), ignoring
     `ANI_CLI_MENU`. rofi is called as `rofi -sort -dmenu -i -p "<prompt>" [-multi-select]`.
   - **Trap 2:** a list with exactly one entry skips the menu entirely (line 23).
   - **Trap 3:** every argument is checked against the options, also in the middle of a
     query (lines 532–601). A query passed as one argument is safe unless it is itself an
     option.

4. **Player stand-in:** a program whose name contains `mpv` receives the complete mpv
   argument list. (Moonreel does not use this hook; it is listed because prior art does.)

5. **History file** with a private `ANI_CLI_HIST_DIR`: gives the title and AniList ID of
   whatever was just resolved.

6. **Internal functions** (the part of the file above the `# MAIN` marker on line 483):

   | Function | Input | Output |
   |---|---|---|
   | `miruro_search "<query>"` | Query with `+` for spaces | Lines `<AniList id>:<site id>:<MAL id>\t<title>` on standard output |
   | `miruro_episodes "<token>"` | A token from search | One episode number per line, sorted |
   | `miruro_media "<episode>" "<sub\|dub>"` | Reads the global `anime_id` | Sets the global `links` (the `All links` lines) and `mal_id`; returns 1 when nothing was found and also when the page request failed (then with a message on standard error). For `sub` it tries the track kinds `ssub` then `sub`. It fetches the playlist of every HLS stream, leaves out those that fail without a message, and takes the audio URL only from a master playlist's audio line. It does not check the episode number: the live run got links for one that does not exist. |
   | `select_quality "<best\|worst\|text>"` | Reads `links` | Sets `video_link`, `refr`, `origin`, `hls`, `audio_link`, `sub_link` |

   They read the globals `miruro_base`, `agent` and `curl_exe`, which are assigned in the
   main section (lines 486, 487, 496).

## Downloads (lines 373–390)

`download "<url>" "<title> Episode <n>" <extra flags>`:

1. The name has the characters `<>:"/\|?*` replaced by `_`.
2. If a subtitle URL exists, fetch it with curl (same user agent, referer and origin,
   10-second limit) into the temp folder as `<name>.vtt`.
3. If there is **no** separate audio URL and `yt-dlp` exists:

   ```
   yt-dlp --ffmpeg-location <ffmpeg> --referer <referer> [--add-header "Origin: <origin>"]
          <url> --no-skip-unavailable-fragments --fragment-retries infinite -N 16
          -P <download dir> -P temp:<tmp dir> -o "<name>.mp4"
   ```

4. Otherwise ffmpeg:

   ```
   ffmpeg [-extension_picky 0] -referer <referer> -headers "Origin: <origin>"
          -loglevel error -stats -i <url>
          [[-extension_picky 0] -referer <referer> -headers "Origin: <origin>" -i <audio url>]
          -c copy "<download dir>/<name>.mp4"
   ```

   `-extension_picky 0` is added only for HLS streams and only if this ffmpeg build lists
   that option for its HLS demuxer.

5. If the subtitle file was fetched, mux it:

   ```
   ffmpeg -y -loglevel error -i <video> -i <name>.vtt -map 0 -map -0:s -map 1
          -c copy -c:s mov_text <name>.subbed.mp4
   ```

   and replace the video with the result. If muxing fails, the `.vtt` is moved next to
   the video instead.

Ranges are downloaded one episode after another. There is no queue, pause or resume.

## ani-skip (README only, not read at source)

`ani-skip -i <MAL id> -e <episode>` prints mpv arguments: `--chapters-file=<temp file>`
and `--script-opts=skip-op_start=…,skip-op_end=…,skip-ed_start=…,skip-ed_end=…`. It needs
its `skip.lua` in mpv's scripts folder. Data comes from the AniSkip API. GPL-3.0.

## Prior art

Read from each project's README on 2026-12-25; activity and quality were not verified.
All had 0 or 1 stars at the time unless noted.

| Project | Stack | How it integrates | Worth noting |
|---|---|---|---|
| maxw205/ani-gui-py | tkinter; Tauri and Electron variants | `ANI_CLI_MENU` bridge plus a `rofi` stand-in on `PATH`; an mpv stand-in captures URL, referer and subtitles | Plays in an HTML video element through a custom protocol that adds the referer; AniSkip; Anime4K through WebGPU. GPL-3.0. |
| fbgs006/AniGUI | Tauri 2 | Runs ani-cli per episode through bash | External mpv with Lua scripts for resume and next/previous; on Windows downloads ani-cli, mpv, fzf and portable Git Bash on first run; AniList sync; one-at-a-time download queue. MIT. |
| leqora/AnimeDesk | Electron, Windows only | Downloads its tools on first run | Fetches a newer ani-cli by itself when the source breaks; pausable queue; watchlist; states the legal grey area in its README. |
| RahifMansoor/ani-widget | tkinter, Windows | Installer carries a patched ani-cli | |
| Zy-XD/ani-cli-gui-zy | Electron and browser | Node re-implementation of the 5.1.5 hianime scraper | Upstream has since moved to another source. |
| ramyrgd6/AniView | PySide6, Fedora only | Wrapper | Embedded mpv. |
| EpplaAlpsoni/Madomi | PySide6, Linux and SteamOS | Wrapper | AniList metadata. |
| keera249/anigui | Rust, egui | Mirrors one person's customised script | |
| acolla9/GravityAnime | Tauri 2, Windows | Plans a Rust rewrite of the script | Early. |
| diegoaybar/vega | Rust, macOS | An mpv-based player built for ani-cli | Listed in upstream's README. |
| vorlie/ani-cli-rs | Rust CLI and library | Independent port by an ani-cli maintainer, 61 stars | Has `search --json`, `episodes --json`, `links --json`, but scrapes different sites (Anikoto). GPL-3.0-only. A GUI named Kioku builds on it. |

What they show: wrapping through the menu hook works; downloading a private toolchain on
Windows is the accepted answer to the shell problem; re-implemented scrapers go stale;
nobody ships one app for all three desktop systems.
