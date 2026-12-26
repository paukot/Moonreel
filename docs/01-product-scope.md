# 1. Product scope

## What Moonreel is

Moonreel is a free desktop anime client. It lets someone browse, search, watch, track and
download anime without opening a terminal. It finds and resolves streams by running
[ani-cli](https://github.com/pystardust/ani-cli); everything a person sees and touches is
Moonreel's own.

It is for people who would never install a shell script, on Linux, Windows, macOS and
Steam Deck. It hosts no video, has no account system of its own, collects nothing and
costs nothing.

## Why it exists

ani-cli works well for people at home in a terminal. About a dozen GUI front ends exist
(see [appendix A](appendix-a-ani-cli-reference.md#prior-art)); all are small hobby
projects, and almost all run on one operating system only. None combines the three things
that make a client worth using daily: it installs without hand setup, it keeps working
when ani-cli's source changes, and it runs on every desktop OS.

## Goals

1. **Zero hand setup.** A first-time user on any supported OS installs one file, runs it,
   and reaches a playing episode. Anything missing (shell runtime on Windows, player,
   download tools) is detected and offered in a setup step.
2. **Survives upstream change.** When ani-cli switches source, users get a working app
   again without an app release, and without waiting for a new pack to be signed
   ([D11](17-decisions.md)).
3. **A real client.** Discovery, posters, show pages, watchlist, history, resume,
   intro skipping, downloads and offline playback, tracker sync.
4. **Full ani-cli parity** for everything a GUI can carry (table below).
5. **Usable with a controller.** Every screen can be driven with a gamepad on a Steam
   Deck, at 1280×800, from a sofa.
6. **Translatable.** No user-visible string is hard-coded.

## Non-goals

These are deliberately out of scope. Each has a reason, so nobody re-opens them by
accident.

| Non-goal | Reason |
|---|---|
| Android, iOS, Ubuntu Touch apps | The script cannot run inside a mobile app; iOS has no distribution path outside review. Termux and iSH users keep using ani-cli itself. |
| Scraping any site Moonreel-side | That is ani-cli's job ([D8](17-decisions.md)). Moonreel talks to licensed metadata APIs only. |
| Choosing or adding sources | ani-cli has one source at a time and no setting for it. Moonreel follows. |
| Subtitle languages other than English, dub languages other than English | ani-cli offers none. |
| A watch-together feature of its own | Syncplay is launched instead ([G5](17-decisions.md)). |
| Automatic download of new episodes | Offered and declined ([D10](17-decisions.md)). |
| Multiple profiles, parental controls | One profile per install ([G20](17-decisions.md)). |
| Accounts, cloud sync of Moonreel's own data | Trackers are the sync mechanism. Export and import files cover backup. |
| Manga, light novels, music | Anime only. |
| Torrent sources, local-network media servers | Different product. |
| Store listings, code signing, sponsorship | [D3](17-decisions.md). |
| A Flatpak on Flathub | Not submitted. A self-hosted Flatpak bundle may be considered after 1.0. |
| Comments, ratings feeds, social features | Trackers already have them. |

## Anti-goals

Things that would make Moonreel a failure even if it technically worked:

- **Looking like a licensed streaming service.** No red-on-black, no "N" shapes, no
  copied layouts. Moonreel must be recognisably its own thing ([D13](17-decisions.md)).
- **Silent network behaviour.** Every host the app contacts is listed in
  [13-legal-and-distribution.md](13-legal-and-distribution.md#network-endpoints) and in
  the app's Privacy settings. Nothing else is ever contacted.
- **Running unreviewed code without the user knowing.** The only path to unsigned shell
  code is a button the user presses after reading a warning ([D11](17-decisions.md)).
- **Hammering the source site.** Requests are made on user action, never in bulk or on a
  timer. Batch downloads resolve at most two episodes at once, with at least a second
  between requests.
- **Touching a user's own ani-cli.** Moonreel's engine lives in its own folder. The
  user's installed ani-cli, its history and its config are never modified unless the user
  turns on history write-back.
- **Breaking when a tracker or metadata service is down.** Playback from search must work
  with AniList, MyAnimeList, Kitsu and AniSkip all unreachable.

## Feature list

Features are numbered so other documents and the roadmap can refer to them.

### Discovery and search

| ID | Feature |
|---|---|
| F-HOME-1 | Home: Continue watching rail (local history) |
| F-HOME-2 | Home: Airing this season, with day-of-week filter |
| F-HOME-3 | Home: Trending now |
| F-HOME-4 | Home: From your watchlist (planning, not started) |
| F-SRCH-1 | Search by title through the engine, results shown with posters |
| F-SRCH-2 | Recent searches, clearable |
| F-SRCH-3 | Exact-match filter on search; a sub/dub filter when the source lists them separately |
| F-SHOW-1 | Show page: banner, poster, titles, synopsis, format, year, status, genres, score, episode count, next airing time |
| F-SHOW-2 | Show page: episode list with watched, in-progress and downloaded states |
| F-SHOW-3 | Show page: related entries (sequels, prequels, side stories) from AniList |
| F-SHOW-4 | Show page: "Wrong show?" manual re-match when the source match is a guess |

### Playback

| ID | Feature |
|---|---|
| F-PLAY-1 | Play an episode in the in-window player (per-OS availability) |
| F-PLAY-2 | Play in external mpv or IINA with full control over the control socket |
| F-PLAY-3 | Play in VLC, Syncplay or a custom command (launch-only) |
| F-PLAY-4 | Sub or dub per play, default in settings |
| F-PLAY-5 | Quality preference (best, worst, specific height) and change during playback |
| F-PLAY-6 | Resume at the exact second; resume prompt |
| F-PLAY-7 | Next, previous, replay, pick episode, auto-play next with countdown |
| F-PLAY-8 | Skip intro, outro and recap (AniSkip), manual button or automatic |
| F-PLAY-9 | English subtitles on/off, size, delay; audio delay; speed; volume |
| F-PLAY-10 | Mini player while browsing (in-window player only) |
| F-PLAY-11 | Now-playing bar with remote controls (external mpv/IINA) |
| F-PLAY-12 | OS media keys and now-playing metadata |
| F-PLAY-13 | Play a range of episodes back to back |

### Library and tracking

| ID | Feature |
|---|---|
| F-LIB-1 | Watchlist with statuses: Watching, Planning, Completed, Paused, Dropped |
| F-LIB-2 | Score (0–10 in half steps), start and finish dates, private notes |
| F-LIB-3 | History view: per-day list of what was watched, clearable |
| F-LIB-4 | Import ani-cli's history file; optional write-back |
| F-LIB-5 | Export and import of Moonreel's library as a JSON file |
| F-TRK-1 | AniList sign-in and two-way sync |
| F-TRK-2 | MyAnimeList sign-in and two-way sync |
| F-TRK-3 | Kitsu sign-in and two-way sync |
| F-TRK-4 | Sync status, conflict prompts, manual "sync now" |

### Downloads

| ID | Feature |
|---|---|
| F-DL-1 | Download one episode, a selection, a range, all, or all unwatched |
| F-DL-2 | Queue with parallel limit; pause, resume, cancel, retry, reorder |
| F-DL-3 | Per-item sub/dub and quality |
| F-DL-4 | Naming template and per-show folders |
| F-DL-5 | Subtitles embedded or as a sidecar file |
| F-DL-6 | Speed limit, minimum free space, temp folder |
| F-DL-7 | Downloaded episodes play offline from the show page and the Downloads screen |
| F-DL-8 | Continue downloading with the window closed (tray) |

### Engine, setup and upkeep

| ID | Feature |
|---|---|
| F-ENG-1 | First-run setup: detect and install missing tools |
| F-ENG-2 | Signed engine packs install automatically |
| F-ENG-3 | "Try newest ani-cli (untested)" escape hatch |
| F-ENG-4 | Engine status, self-test and health banner |
| F-ENG-5 | In-app updater for the app itself |
| F-ENG-6 | Diagnostics export |

### Everywhere

| ID | Feature |
|---|---|
| F-UI-1 | Dark theme (default) and light theme |
| F-UI-2 | Full keyboard operation |
| F-UI-3 | Controller mode: spatial navigation, larger targets, on-screen hints |
| F-UI-4 | All strings translatable; language switch without restart |
| F-UI-5 | New-episode notifications while the app is open (off by default) |
| F-UI-6 | Discord presence (off by default, late phase) |

## Parity with ani-cli 5.2.4

Every ani-cli capability, and what happens to it in Moonreel.

| ani-cli | Moonreel |
|---|---|
| Search by query | F-SRCH-1 |
| `-S`, select nth result | Clicking a result |
| `-e`, `-r` episode, range, `-1` for last | Episode list, range play (F-PLAY-13), range download (F-DL-1) |
| `-q` quality | F-PLAY-5, F-DL-3 |
| `--dub`, `ANI_CLI_MODE` | F-PLAY-4 |
| `-c` continue from history | F-HOME-1 |
| `-d` download, `ANI_CLI_DOWNLOAD_DIR`, `ANI_CLI_TMP_DIR` | F-DL-* |
| `-D` delete history | Clear history (F-LIB-3) |
| `-l` log view | App log viewer and diagnostics (F-ENG-6) |
| `-s` Syncplay | F-PLAY-3 |
| `-v` VLC | F-PLAY-3 |
| mpv, IINA, Flatpak mpv | F-PLAY-2 |
| `ANI_CLI_PLAYER=catt` (Chromecast) | Custom player command (F-PLAY-3) |
| `--skip` (ani-skip) | F-PLAY-8, without the script |
| `-N` next-episode countdown | Next airing time on the show page and Home (F-SHOW-1, F-HOME-2) |
| `--no-detach`, `--exit-after-play` | Not applicable; Moonreel owns the player lifecycle |
| `--rofi`, `--dmenu`, `ANI_CLI_MENU` | Not applicable; the GUI is the menu |
| `ANI_CLI_EXACT` | F-SRCH-3 |
| `-U` self-update | F-ENG-2, F-ENG-3 |
| Next, previous, replay, select, change quality menu | F-PLAY-7, F-PLAY-5 |
| Android (Termux), iOS (iSH) players | Non-goal |

## What "done" means for 1.0

- Every feature above is implemented on Linux, Windows and macOS, with two allowed
  exceptions, each named in the release notes: the in-window player may be missing on
  macOS if its spike fails (the fallback is external mpv or IINA), and items dropped under
  the roadmap's cut order ([16](16-roadmap.md#what-can-be-cut-without-breaking-the-product)).
- The acceptance checklist in [15-testing.md](15-testing.md#release-checklist) passes on
  each tier 1 platform and on a Steam Deck.
- A source switch upstream has been handled through an engine pack alone, without an app
  release: in the field if one happened before 1.0, otherwise as a rehearsal with a test
  manifest and a changed fake script ([15](15-testing.md)).
