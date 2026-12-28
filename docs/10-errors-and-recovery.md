> **2026-12-28 Local-Library Pivot:** Error codes under `engine.*` and `downloads.*` are
> retired. New error codes under `library.*` (`library.root_not_found`,
> `library.root_duplicate`, `library.scan_failed`, `library.file_missing`) cover local
> library scanning and playback.

# 10. Errors and recovery

## Principles

1. **Rust returns codes, the page shows words.** Every failure crossing IPC is a
   `CommandError { code, params, retryable, detail }`
   ([03](03-architecture.md#ipc-contract)). The page looks up
   `errors.<code>.title`, `errors.<code>.body` and, if present, `errors.<code>.action` in
   the translation files. `detail` is English, for logs and the diagnostics view only.
2. **An unknown code is not a crash.** The page falls back to the module's generic text
   (`errors.<module>.generic`) and shows the code in small print.
3. **Say what happened, what it means, what to do.** No raw exit codes, no stack traces,
   no "Error: undefined".
4. **Never lose the user's place.** A failed play keeps its position; a failed download
   keeps its queue slot; a failed sync keeps its queue entry.
5. **Do not retry blindly against the source.** Each engine attempt costs the site several
   requests. Automatic retries are listed below and nowhere else.
6. **One error, one surface.** An error shows where the user was looking, not also as a
   toast and a banner.

## Where errors appear

| Surface | Used for | Example |
|---|---|---|
| Inline, in the area that failed | Loading a list, a show, an episode list | "Could not reach the source" with Retry in the episode list |
| Player overlay (in-window player) or the now-playing bar's error state (external players) | Anything during a play | "This episode has no dub" with [Play sub] |
| Row state | A download job, a sync entry | Failed row with reason and actions |
| Toast | Background events and soft failures | "1080p not available, playing 720p" |
| Banner | Conditions that affect the whole app | Engine health, offline, update available |
| Dialog | Only when a decision is needed before anything else can happen | Sync conflict, first-sync summary |

## Automatic recovery

| Situation | What Moonreel does by itself |
|---|---|
| Bridge reports a mismatch (exit 70) | Marks the pack fallback-only, repeats the operation once in fallback mode |
| A show is no longer where its search result was (fallback mode) | Searches for it once more by its title and repeats the operation once at the new address ([04](04-engine-ani-cli.md#an-address-of-the-other-mode)) |
| Stream fails to load, dies mid-play or ends [too early](05-player.md#when-a-stream-dies-mid-play) | Resolves again once and reloads at the same position |
| Preferred back end will not start | Falls back embedded → mpv → VLC, with a toast |
| In-window player crashed at start last time | Uses an external back end and explains once |
| Download job fails | Retries per `downloads.retries` with growing waits, except for the codes marked "no" below and the engine codes listed in [06](06-downloads.md#5-pause-resume-cancel-retry) |
| Three download jobs in a row fail on engine errors | Pauses the queue. The engine banner follows only the health rule in [04](04-engine-ani-cli.md#health), which these failures count towards |
| Tracker push fails | Retries after 1 min, 5 min, 30 min, 2 h, then daily for 7 days |
| AniList or tracker answers 429 | Waits for `Retry-After`, then continues |
| Managed tool download fails its checksum | Deletes the file, tries the next URL in the manifest, then fails |
| Subtitle fetch or mux fails in a download | Completes without embedded subtitles, with a warning badge |
| Keychain unavailable | Uses the secrets file and says so once |
| Subprocess outlives its timeout | Kills the whole process group |

## Catalogue

"Retry" in the action column means a Retry button that repeats the same request. Codes
are stable; never rename one, add a new one instead.

### engine

| Code | Params | Message (English source) | Action |
|---|---|---|---|
| `engine.no_pack` | | The engine is missing. | [Repair] reinstalls the bundled pack |
| `engine.pack_invalid` | `pack` | The engine files were changed or damaged. | [Repair]; the pack is not run |
| `engine.pack_revoked` | `pack` | This engine was withdrawn, and there is no other one yet. | Opens the Engine page |
| `engine.runtime_missing` | | Moonreel needs a shell runtime to find streams. | [Open Tools] |
| `engine.dependency_missing` | `program` | A program the engine needs is missing: {program}. | [Open Tools] |
| `engine.cloudflare_blocked` | | The site's protection blocked the request. | [Install protection helper] (curl-impersonate) if absent; otherwise "Try again later" and Retry |
| `engine.network` | | Could not reach the source. Check your connection. | Retry |
| `engine.http_status` | `status` | The source answered with an error ({status}). | Retry; counts toward the health banner, except 5xx, 408 and 429 |
| `engine.timeout` | `seconds` | The source took too long to answer. | Retry |
| `engine.no_episodes` | | No episodes are out yet. | None |
| `engine.no_sources` | `mode` | There is no {mode} version from the current source. | [Play sub] or [Play dub], whichever exists |
| `engine.no_valid_sources` | | This episode is out but not playable yet. Try again later. | Retry; counts toward the health banner |
| `engine.episode_not_released` | | This episode is not out yet. | Refreshes the episode list |
| `engine.invalid_episode` | | That episode is not in the list any more. | Refreshes the episode list |
| `engine.result_shifted` | | The source's results changed. Finding the show again… | Automatic re-search; shown only if that fails |
| `engine.parse_failed` | | Moonreel could not understand the source's answer. The source may have changed. | Retry; [Check for engine update]; counts toward the health banner |
| `engine.upstream_failed` | | Something went wrong in the source script. | Retry; counts toward the health banner |
| `engine.internal` | | Something went wrong inside Moonreel. | [Export diagnostics] |

One more code has no row because it is never shown: `engine.cancelled` ends an operation that
the app itself stopped, such as a search replaced by a newer one.

`engine.source_changed` is no error either: it is the code of the health banner
([04](04-engine-ani-cli.md#health)).

### player

| Code | Params | Message | Action |
|---|---|---|---|
| `player.no_backend` | `reason`, `command`, `family` | No video player was found. | [Open Tools]; [Play with…] |
| `player.backend_start_failed` | `backend`, `used` | {backend} did not start. | Automatic fallback; the toast adds "Using {used} instead." |
| `player.embedded_init_failed` | | The built-in player could not start on this system. Moonreel will use {backend} instead. | [Try again] in Settings → Players |
| `player.load_failed` | | The stream could not be loaded. | Retry; [Play with…] |
| `player.stream_failed` | | The stream stopped. Your position is saved. | Retry; [Play with…] |
| `player.file_missing` | | The downloaded file is gone. | [Stream instead]; marks the file missing |
| `player.file_failed` | | The downloaded file could not be played to its end. It may be damaged. | [Play with…], [Show downloads] |
| `player.ipc_lost` | | Lost the connection to the player. Controls are unavailable for this episode. | None; session continues as launch-only |

### downloads

| Code | Params | Message | Auto-retry | Action |
|---|---|---|---|---|
| `downloads.tool_missing` | `tool`; from `downloads_estimate` also `command` and `family` where there is no copy at all and the command is known, or `reason` (`too_old`) and `needed` | {tool} is needed for downloads. With `too_old`: {tool} is too old for downloads; {needed} or newer is needed. | no | [Install download tools] |
| `downloads.disk_full` | `free`, `needed` (bytes; missing when a tool ran into it) | There is not enough free space. Downloads are paused. | no | [Open settings], [Resume] |
| `downloads.file_exists` | `path` | A file with this name already exists. | no | [Add to library], [Replace] |
| `downloads.duplicate` | | Already downloaded or in the queue. | no | None |
| `downloads.permission_denied` | `path` | Moonreel cannot write to this folder. | no | [Choose another folder] |
| `downloads.trash_unavailable` | | This file cannot be put in the trash. | | [Delete permanently] |
| `downloads.file_missing` | | The downloaded file is gone. | | The row turns grey |
| `downloads.proxy_unsupported` | | This download cannot use the proxy that is set. It needs an http:// proxy. | no | [Open settings] |
| `downloads.tool_failed` | `tool`, `exit_code` | The download stopped unexpectedly. | yes | Retry |
| `downloads.stalled` | | The download stopped making progress. | yes | Retry |
| `downloads.output_invalid` | `found_s`, `expected_s` (only when the file is just too short) | This episode was not downloaded properly. | started over once | Retry; [Keep anyway] with the params |
| `downloads.pause_restarts` | | This download starts over when resumed. | | Informational, shown on pause of an ffmpeg job |
| `downloads.batch_too_large` | `count` | Confirmation needed for {count} episodes. | | Confirm dialog |

### catalog

| Code | Params | Message | Action |
|---|---|---|---|
| `catalog.network` | | Could not load listings. | Retry; cached data is shown where it exists |
| `catalog.rate_limited` | `seconds` | AniList asked Moonreel to slow down. Trying again in {seconds} s. | Automatic |
| `catalog.not_found` | | This show is not on AniList any more. | Remove or re-match |
| `catalog.bad_response` | | AniList sent something unexpected. | Retry; logged with the response shape |
| `catalog.not_identified` | | This show could not be identified, so it can be played but not tracked or downloaded. | Match to AniList |
| `catalog.image_failed` | | (none; placeholder shown) | Refetched next time |

### tracker

| Code | Params | Message | Action |
|---|---|---|---|
| `tracker.auth_expired` | `tracker` | Sign in to {tracker} again to keep syncing. | [Sign in] |
| `tracker.auth_cancelled` | `tracker` | Sign-in was not completed. | [Try again] |
| `tracker.auth_state_mismatch` | | The sign-in answer did not match a request from this app. It was ignored. | [Try again] |
| `tracker.client_revoked` | | MyAnimeList no longer accepts this app's ID. | Guidance to the own-ID field |
| `tracker.rate_limited` | `tracker`, `seconds` | {tracker} asked Moonreel to slow down. | Automatic |
| `tracker.network` | `tracker` | Could not reach {tracker}. Changes will sync later. | Automatic retries; [Sync now] |
| `tracker.not_on_service` | `tracker` | This show is not listed on {tracker}. | None |
| `tracker.rejected` | `tracker` | {tracker} did not accept the change. | [Export diagnostics]; entry stays marked |
| `tracker.keychain_unavailable` | | No system keychain is available, so sign-in details are kept in a file on this device. | One-time notice |

### setup (tools)

| Code | Params | Message | Action |
|---|---|---|---|
| `setup.download_failed` | `tool` | Could not download {tool}. | Retry; [Choose a file…] |
| `setup.checksum_mismatch` | `tool` | The downloaded {tool} did not pass its integrity check and was deleted. | Retry |
| `setup.extract_failed` | `tool`, `reason` (`disk_full`, `archive` or `write`), with `disk_full` where known `free` and `needed` | Could not unpack {tool}. With `disk_full`: There is not enough free space to unpack {tool}. Free some and try again. | Retry |
| `setup.not_working` | `tool` | The downloaded {tool} does not run on this system and was deleted. | Shows the command |
| `setup.list_unavailable` | | Could not get the list of tools that Moonreel can install. | Retry |
| `setup.no_list` | `tool` | This version of Moonreel cannot install tools itself. Install {tool} on your system, or choose its file. | Shows the command; [Choose a file…]. Given by a build without manifest keys |
| `setup.in_use` | `tool` | Pause the downloads first, then remove {tool}. | None |
| `setup.remove_failed` | `tool` | Moonreel's copy of {tool} could not be deleted and is still installed. Check that you may change the files in Moonreel's data folder. | Retry |
| `setup.files_left` | `tool` | Moonreel's copy of {tool} is no longer used, but some of its files could not be deleted. Moonreel tries again at the next start. | None |
| `setup.path_invalid` | `tool` | That file is not a working {tool}. | Choose again |
| `setup.unsupported_platform` | `tool` | Moonreel cannot install {tool} on this system. Install it with your package manager. | Shows the command |
| `setup.other_first` | `tool`, `path` | ani-cli would still use {path}, because it looks for that name first. Choose that file, or remove it. | Choose again |
| `setup.version_too_old` | `tool`, `found`, `needed` | {tool} {found} is too old; {needed} or newer is needed. | Given for a chosen file: choose again; [Install a newer copy for Moonreel] |

### updates

| Code | Params | Message | Action |
|---|---|---|---|
| `updates.manifest_unreachable` | | Could not check for engine updates. | Retry; mirrors are tried automatically first |
| `updates.signature_invalid` | | The engine update list failed its signature check and was ignored. | None; logged; the last good list stays in use |
| `updates.manifest_rollback` | | An older engine update list was offered and ignored. | None; logged |
| `updates.pack_checksum_mismatch` | `pack` | An engine update failed its integrity check and was not installed. | Retry |
| `updates.pack_needs_newer_app` | `pack`, `version` | A newer engine needs Moonreel {version} or later. | [Update Moonreel] |
| `updates.manifest_unsupported` | | The engine update list needs a newer Moonreel. | [Update Moonreel]; the last good list stays in use |
| `updates.pack_install_failed` | `pack` | An engine update could not be downloaded or saved. | Retry |
| `updates.pack_unknown` | `pack` | This engine version is not available any more. | None |
| `updates.pack_not_newest` | `pack` | There is a newer engine version. To go back to an older one, use it instead. | None; [Use] on the pack |
| `updates.pack_in_use` | `pack` | This engine version is needed and cannot be removed. | None |
| `updates.untested_fetch_failed` | | Could not download the newest ani-cli. | Retry |
| `updates.untested_rejected` | | The downloaded file does not look like ani-cli and was not used. | None |
| `updates.untested_withdrawn` | | The newest ani-cli has been withdrawn for Moonreel, so it is not used. | None |
| `updates.untested_expired` | | The downloaded ani-cli is no longer here. Download it again. | [Download again] |
| `updates.app_check_failed` | | Could not check for app updates. | Silent unless the user pressed "Check now" |
| `updates.app_install_failed` | `reason`: `download`, `signature`, `not_writable`, `replaced` or `disk`; `path` with the third and fourth | The update could not be installed. For a reason: The new version could not be downloaded. / The downloaded file is not one the project has signed. / Moonreel may not replace {path}. / {path} has changed since Moonreel started. Restart Moonreel and try again. / The new version could not be saved. Check that there is enough free space. | [Open download page]. The old version is in its place in every case |
| `updates.app_busy` | `downloads`, `playing` | Downloads or playback would stop. | Never shown as an error: the page asks before it goes on ([12](12-updates.md#the-app)) |
| `updates.app_unsupported_install` | | This copy of Moonreel cannot update itself. | [Open download page] |

### storage and app

| Code | Params | Message | Action |
|---|---|---|---|
| `storage.newer_schema` | | This data was written by a newer Moonreel. | [Open download page]; app is read-only |
| `storage.migration_failed` | `backup`, if a copy was made | Moonreel could not update its data. Your previous data was kept. | [Export diagnostics]; the backup file is named |
| `storage.corrupt` | | Moonreel's database is damaged. | [Restore backup], [Start fresh], [Export diagnostics] ([Damaged data](#damaged-data)) |
| `storage.io` | | Could not read or write Moonreel's data. | Free-space and permission hints |
| `library.import_invalid` | | That file is not a Moonreel library export. | None |
| `library.import_newer` | | That file is from a newer Moonreel. Update Moonreel to import it. | None |
| `library.import_unreadable` | | That file could not be read. | None |
| `library.export_failed` | `path` | Could not write {path}. Choose another place. | Choose another place |
| `library.anicli_unreadable` | `path` | Could not read ani-cli's history at {path}. | Retry |
| `app.setting_invalid` | `key` | That value is not allowed. | Inline, next to the control |
| `app.internal` | | Something went wrong inside Moonreel. | [Export diagnostics] |
| `app.cannot_restart` | | Moonreel was moved or renamed since it started. Close it and start it again. | None. Nothing was changed yet ([Damaged data](#damaged-data), and "Restart now" of [an update](12-updates.md#the-app)) |
| `app.export_failed` | `path` | Could not write {path}. Choose another place. | Choose another place |
| `app.export_in_own_folder` | `path` | {path} is inside a folder that Moonreel uses for its own files. Choose another place. | Choose another place |

## Crashes

| What crashes | Handling |
|---|---|
| A Rust task panics | Caught at the task boundary; the command fails with `app.internal`; logged with a backtrace. The app keeps running. |
| The host process crashes | On next start: jobs in active states return to Queued; the last saved position (at most 5 s old) is used; if the crash happened during in-window player start, `playback.embedded_disabled_reason` is set. |
| The WebView's content process crashes | The host loads the page again, and state is rebuilt from `app_bootstrap()`, `player_state()` and `downloads_list()`. A running playback session and the downloads survive because they live in Rust, and a closed window stays closed. A second death within 30 s is only logged, so that nothing loops. |
| An engine, download or player subprocess crashes | Treated as that operation's failure, with the exit status in `detail`. |

No crash reports are sent anywhere. The user can export diagnostics and attach them to an
issue by hand.

## Damaged data

With `storage.migration_failed` or `storage.corrupt` there is nothing of the app to show:
the whole window says what happened, with the heading under the focus, and offers to
[export diagnostics](#diagnostics-bundle) and to quit. `storage.newer_schema` and
`storage.io` keep the app, with a banner.

Only `storage.corrupt` offers two ways out, each asked about first and each ending in a
restart. The commands refuse every other state, and change nothing when this program could not be
started again (`app.cannot_restart`): an AppImage goes on running after it was moved.

- **Restore backup** is there when `moonreel.db.bak-<n>` is, with `n` no higher than the
  newest schema the app knows; the newest one is taken, and its date is shown.
  `app_bootstrap` carries it as `backup_date`.
- **Start fresh** removes the database, so that the next start makes a new one.

Both first copy the database, with its `-wal`, `-shm` and `-journal` files, to
`moonreel.db.damaged-<unix time>` beside it, and take nothing away when that fails. A
step that is cut off leaves the damaged database, and with it this screen, or the restored
one; never no database. Damage that SQLite finds only later, in a page it had not read at
start, does not lead here.

## Logs

- Files: `<logs>/moonreel.log.YYYY-MM-DD`, one per day (UTC), the newest seven kept
  ([03](03-architecture.md#logging)).
- Each line: UTC time, level, module, message, key-value fields.
- Always logged at `info`: app start with version and OS; every engine operation with
  pack, mode, outcome code and duration; every subprocess start, with queries and titles
  in its arguments replaced by `<query>` and `<title>` (the source's ID of a show counts as
  a title); back end selection;
  download state changes; sync runs with counts; update checks.
- At `debug` a query or a title in a program's arguments is written in full, inside a mark
  (`⟨query:…⟩`, `⟨title:…⟩`) by which the diagnostics bundle finds it again. Where the
  script's own words go into an error's `detail`, the query is `<query>` at every level.
- Never logged: tokens, the Kitsu password, full stream URLs (only scheme, host and first
  path segment), search queries at `info` level (they are logged at `debug` only), file
  paths outside Moonreel's own folders (the home directory prefix is replaced by `~`).
- Settings → Advanced has a log viewer: the newest 500 entries of today's file and the one
  before, with a level filter and Copy. A line without a time belongs to the entry before.

## Diagnostics bundle

`app_export_diagnostics(removeTitles)` asks where, writes
`moonreel-diagnostics-<date>.zip` there and answers `false` when the dialog was closed. The
file is meant to be attached to a public report, so nothing in it may be private. Contents:

| File | Content |
|---|---|
| `summary.txt` | App version, build, install kind, OS, architecture, WebView version, display server, language setting and system locale, state and version of the data. The graphics card is not read yet |
| `engine.json` | Status, packs, list date and last check error, banner, last 100 health rows without the hashed show key |
| `tools.json` | Each tool as `setup_status` has it: found or not, version, path, origin |
| `players.json` | Each back end: available, reason, version, path |
| `settings.json` | Every setting. Switches and numbers as they are; text only where it is one of a fixed set. A proxy is its scheme and whether it has a sign-in, a program its file name, a folder "default", "under the home folder" or "elsewhere", arguments and a custom command their number, client IDs "set" or "empty" |
| `downloads.json` | Queue, and per job state, tool, quality, sizes, attempts and error code; no show, no episode, no folder |
| `trackers.json` | Empty until a tracker can be connected; then, per tracker: connected or not, queue length, last error code; no user names |
| `logs/` | The two newest log files, at most the last 2 MB of each |

Each file is written from a struct with named fields, so a field added elsewhere does not
reach it by itself. Without a usable database `settings.json` holds the defaults, which are in
force then. The bundle still has the summary and the
logs; what could not be read says `{"unavailable": "<code>"}`.

Every log line loses, in this order: the queries and, with the box ticked, the titles and
show IDs that a line marks; the server, user and password of a proxy from the settings or the
environment, and what follows `Bearer`, `token=`, `sig=` and the like; the rest of every
URL and the home folder; the name of every server but Moonreel's own and this machine;
every path outside the system's program folders and Moonreel's own; every stored search
and, with the box ticked, every stored title and source ID of a show in the database.
A folder of Moonreel's own on a server (`\\server\…`, such as a redirected profile) counts as
outside, because its path names the server and mostly the user.

Before saving, the dialog shows the file list and says: "This file contains no passwords
or sign-in tokens. It may contain show titles from the log. Look through it before
sharing." A checkbox "Remove show titles", ticked to begin with, replaces the titles and IDs
of a show with `<show 1>`, `<show 2>` and so on, numbered anew in every export, so that one
can still see which lines are about the same show and not which show it is. A title of no
known show becomes `<title>`.

## Reporting a problem

Settings → About → "Report a problem" opens the project's issue page in the browser. The
template asks for the diagnostics bundle, what was clicked and what happened. The app
never files anything by itself. The issue tracker's rules
([13](13-legal-and-distribution.md#the-projects-public-face)) are linked from the same
page.
