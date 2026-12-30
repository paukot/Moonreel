# 10. Errors and recovery

## Principles

1. **Rust returns codes, the page shows words.** Every failure crossing IPC is a
   `CommandError { code, params, retryable, detail }`
   ([03](03-architecture.md#ipc-contract)). The page looks up
   `errors.<code>.title` and `errors.<code>.body` in the translation files
   (`src/app/errorText.ts`). `detail` is English, for logs and the diagnostics view only.
2. **An unknown code is not a crash.** The page falls back to the module's general text
   (`errors.<module>.generic`, then `errors.app.generic`) and, where the surface has room
   for it, shows the code in small print.
3. **Say what happened, what it means, what to do.** No raw exit codes, no stack traces,
   no "Error: undefined".
4. **Never lose the user's place.** A play that fails keeps its position; a sync that
   fails changes nothing here.
5. **Do not retry blindly.** The page retries nothing by itself: the query cache is set
   to no retries (`src/app/queryClient.ts`). What the host repeats is listed under
   [Automatic recovery](#automatic-recovery) and nowhere else.
6. **One error, one surface.** An error shows where the user was looking, not also as a
   toast and a banner.

## Where errors appear

| Surface | Used for | Shows |
|---|---|---|
| The whole window | `storage.corrupt` and `storage.migration_failed`: there is nothing of the app to show | Title and body, the copy that was kept, and the ways out of [Damaged data](#damaged-data) |
| Banner under the top bar, one at a time | A database that can be read but not changed (`storage.newer_schema`, `storage.io`), or a start whose first answer failed. Then an update, then "You are offline" with "Retry" | The body, and the code when it has no text of its own. The first kind cannot be put away |
| In place of the content that failed (`LoadError`) | A list, a show, a search | Title, body, the code when it has no text of its own, "Retry" where the request can be repeated, "Open Tools" for `player.no_backend`, "Export diagnostics" for `app.internal` |
| In place of a screen that failed to draw | A fault of the page itself | Title, body, "Reload", and "Export diagnostics" for `app.internal` |
| Under the row of a setting | `app.setting_invalid` | The body; the control goes back to the stored value |
| Over the video, or in the now-playing bar for an external player | Anything during a play ([02](02-screens-and-flows.md#external-playback)) | Title and body |
| Toast | A command that failed behind a button, and notices of the host (`moonreel://notify/toast`) | Title and body. A failure stays until it is closed |
| Dialog | Only where a decision comes first | The question |

"Offline" is never read from the system: the banner follows whether the last request to
AniList got an answer (`moonreel://app/connection`).

"Retry" keeps the focus while the request runs. Once its box is gone the focus goes to the dialog
it was in, or to the title of the screen.

Not every failure has its surface yet: a tracker's error text names no tracker
([Catalogue](#catalogue)).

## Automatic recovery

| Situation | What Moonreel does by itself |
|---|---|
| The player that was asked for does not start | Tries the next of `embedded`, `mpv`, `vlc` and says so in a toast (`player.backend_start_failed`, [05](05-player.md#back-ends)) |
| AniList answers 429 | Stops every catalog request for the time `Retry-After` names (60 s without it, an hour at most), then sends the request once more. A second 429 is `catalog.rate_limited` |
| AniList says that three requests or fewer are left | Stops every catalog request for 60 s |
| AniList answers again after a request that failed | Fetches the shows of the lists and the history that it has not described yet |
| Skip times cannot be fetched | Plays without them. The failure is not stored, so the next play asks again |
| Episode titles cannot be fetched from Kitsu | Shows the stored ones, however old, or none |
| A picture cannot be loaded | The placeholder stays; the next visit tries again |
| The keychain cannot be used | Keeps the tokens in a file only the user can read, and moves them into the keychain when it answers again ([07](07-data-and-storage.md#secrets)) |
| A MyAnimeList token ends within a minute | Asks for a new one before the request |
| A tracker answers 429 | Waits as long as it is told, then goes on. A third refusal of one request is `tracker.rate_limited` ([08](08-metadata-and-trackers.md#rate-limit)) |
| A change does not reach a tracker | Tries again after 1 min, 5 min, 30 min and 2 h, then daily for 7 days ([08](08-metadata-and-trackers.md#what-waits)) |
| The page's process dies | Loads the page again ([Crashes](#crashes)) |
| "Delete all data" was cut off | Finishes it at the next start, before anything is opened |
| The log level `debug` has lasted 24 hours | Sets it back to `info` |

Nothing else is repeated.

## Catalogue

A test compares this catalogue with `src/locales/en/errors.json` in both directions:
every row needs a title and a body there, and every text there needs a row here. Codes
are stable; never rename one, add a new one instead. Params are written `{name}` here
and `{{name}}` in the file.

"Retry" in the action column means the error is marked `retryable`: the same request can
be made again, and surfaces that have a Retry button show it.

### player

| Code | Params | Message (English source) | Action |
|---|---|---|---|
| `player.no_backend` | `reason`, `command`, `family` | No video player was found. | [Open Tools] |
| `player.backend_start_failed` | `backend`, `used` | {backend} did not start. | None. As a toast its text ends "Using {used} instead." |
| `player.embedded_init_failed` | | The built-in player could not start on this system. Moonreel will use {backend} instead. | Not produced by this version |
| `player.load_failed` | | The stream could not be loaded. | Retry. Not produced by this version |
| `player.stream_failed` | | The stream stopped. Your position is saved. | Retry. Not produced by this version |
| `player.file_missing` | | The file is not there any more. | The file is marked missing |
| `player.file_failed` | | The file could not be played to its end. It may be damaged. | None. The position is saved |
| `player.ipc_lost` | | Lost the connection to the player. Controls are unavailable for this episode. | None. mpv plays on without controls |

When each arises is in [05](05-player.md#errors). Four more codes of the player are
notices, never errors, and have their text in `notices.json`: `player.progress_not_saved`,
`player.range_ended`, `player.queue_full` and `player.screenshot_saved`.

### catalog

| Code | Params | Message | Action |
|---|---|---|---|
| `catalog.network` | | Could not load listings. | Retry. What is stored stays on screen |
| `catalog.rate_limited` | `seconds` | AniList asked Moonreel to slow down. Trying again in {seconds} s. | Retry |
| `catalog.not_found` | | This show is not on AniList any more. | None |
| `catalog.bad_response` | | AniList sent something unexpected. | Retry. The detail names what was wrong |
| `catalog.image_failed` | | (none; the placeholder is shown) | Retry at the next visit |
| `engine.result_shifted` | | The source's results changed. Finding the show again… | None. See below |

`engine.result_shifted` keeps the name it had when shows came from a source. Today it is
the answer of "Wrong show?" when another AniList entry is chosen for a show that has no
address stored from version 0.1, which is every show added since
([08](08-metadata-and-trackers.md#wrong-show)). Its text no longer says what happened.

### tracker

| Code | Params | Message | Action |
|---|---|---|---|
| `tracker.auth_expired` | | Sign in to {tracker} again to keep syncing. | The account is marked "needs sign-in" |
| `tracker.auth_cancelled` | | Sign-in was not completed. | Sign in again. The browser came back without an answer |
| `tracker.auth_state_mismatch` | | The sign-in answer did not match a request from this app. It was ignored. | None. A sign-in that waits keeps waiting |
| `tracker.client_revoked` | | MyAnimeList no longer accepts this app's ID. | The account is marked; sync skips it |
| `tracker.rate_limited` | `seconds`, when the service named them | {tracker} asked Moonreel to slow down. | Retry |
| `tracker.network` | | Could not reach {tracker}. Changes will sync later. | Retry |
| `tracker.not_on_service` | | This show is not listed on {tracker}. | None |
| `tracker.rejected` | | {tracker} did not accept the change. | None. Also the answer when no client ID is set |
| `tracker.keychain_unavailable` | | No system keychain is available, so sign-in details are kept in a file on this device. | Not produced by this version |

The texts name `{tracker}`, and no code sends that param yet, so the name is missing
where they are shown. What causes each code is in
[08](08-metadata-and-trackers.md#tracker-errors).

### setup

| Code | Params | Message | Action |
|---|---|---|---|
| `setup.path_invalid` | `tool` | That file is not a working {tool}. | Choose again |
| `setup.version_too_old` | `tool`, `found`, `needed` | {tool} {found} is too old; {needed} or newer is needed. | Choose again |

### updates

| Code | Params | Message | Action |
|---|---|---|---|
| `updates.app_check_failed` | | Could not check for app updates. | Retry. Silent unless the user pressed "Check now" |
| `updates.app_install_failed` | `reason`: `download`, `signature`, `not_writable`, `replaced` or `disk`; `path` with the third and fourth | The update could not be installed. For a reason: The new version could not be downloaded. / The downloaded file is not one the project has signed. / Moonreel may not replace {path}. / {path} has changed since Moonreel started. Restart Moonreel and try again. / The new version could not be saved. Check that there is enough free space. | [Open download page]. The old version is in its place in every case |
| `updates.app_busy` | `downloads`, `playing` | Downloads or playback would stop. | Never shown as an error: the page asks before it goes on ([12](12-updates.md#the-app)) |
| `updates.app_unsupported_install` | | This copy of Moonreel cannot update itself. | [Open download page] |

### storage

| Code | Params | Message | Action |
|---|---|---|---|
| `storage.newer_schema` | | This data was written by a newer Moonreel. | None. The data can be read and not changed |
| `storage.migration_failed` | `backup`, if a copy was made | Moonreel could not update its data. Your previous data was kept. | [Export diagnostics]; the copy is named ([Damaged data](#damaged-data)) |
| `storage.corrupt` | | Moonreel's database is damaged. | [Restore backup], [Start fresh], [Export diagnostics] ([Damaged data](#damaged-data)) |
| `storage.io` | | Could not read or write Moonreel's data. | Retry |

### library

| Code | Params | Message | Action |
|---|---|---|---|
| `library.root_not_found` | | That folder is not there. Check that its drive is connected. | None. A scan passes over such a folder and goes on |
| `library.root_duplicate` | | That folder is already in the library. | None |
| `library.root_nested` | | That folder is inside a folder of the library, or has one inside it. Remove the other one first. | None |
| `library.scan_failed` | | A library folder could not be read. Check that Moonreel may read it. | None |
| `library.match_failed` | | AniList could not be asked which shows these files are. Scan again later. | None |
| `library.file_missing` | | This file is not in the library any more. Scan the folders again. | None |
| `library.import_invalid` | | That file is not a Moonreel library export. | None |
| `library.import_newer` | | That file is from a newer Moonreel. Update Moonreel to import it. | None |
| `library.import_unreadable` | | That file could not be read. | None |
| `library.export_failed` | `path` | Could not write {path}. Choose another place. | Choose another place |

### app

| Code | Params | Message | Action |
|---|---|---|---|
| `app.setting_invalid` | `key` | That value is not allowed. | Shown under the row of the setting |
| `app.internal` | | Something went wrong inside Moonreel. | [Export diagnostics] |
| `app.cannot_restart` | | Moonreel was moved or renamed since it started. Close it and start it again. | None. Nothing was changed yet ([Damaged data](#damaged-data), and "Restart now" of [an update](12-updates.md#the-app)) |
| `app.export_failed` | `path` | Could not write {path}. Choose another place. | Choose another place |
| `app.export_in_own_folder` | `path` | {path} is inside a folder that Moonreel uses for its own files. Choose another place. | Choose another place |

## Crashes

| What crashes | Handling |
|---|---|
| A command panics | Caught around the command (`guarded`): it fails with `app.internal`, and the panic is logged with its place and a backtrace. The app keeps running |
| The host process crashes | Nothing is done about it at the next start. The position of an episode is at most 5 s old, since it is saved that often ([05](05-player.md#a-playback-session-step-by-step)); the sitting that was cut off has no row in the history, which is written when a sitting ends |
| The process that draws the page dies | The host loads the page again, and the page rebuilds itself from `app_bootstrap()` and `player_state()`. A running playback session lives in Rust and goes on, and a closed window stays closed. A second death within 30 s is only logged, and the page stays empty, so that nothing loops |
| A player that Moonreel started ends or stops answering | That play fails or goes on without controls ([05](05-player.md#errors)) |

No crash reports are sent anywhere. The user can export diagnostics and attach them to an
issue by hand.

## Damaged data

With `storage.migration_failed` or `storage.corrupt` there is nothing of the app to show:
the whole window says what happened, with the heading under the focus, and offers to
[export diagnostics](#diagnostics-bundle) and to quit. `storage.newer_schema` and
`storage.io` keep the app, with a banner.

Only `storage.corrupt` offers two ways out, each asked about first and each ending in a
restart. The commands refuse every other state, and change nothing when this program
could not be started again (`app.cannot_restart`): an AppImage goes on running after it
was moved.

- **Restore backup** (`app_restore_backup`) is there when `moonreel.db.bak-<n>` is, with
  `n` no higher than the newest schema the app knows; the newest one is taken, and its
  date is shown. `app_bootstrap` carries it as `backup_date`. The backup itself stays.
- **Start fresh** (`app_start_fresh`) removes the database, so that the next start makes
  a new one.

Both first copy the database, with its `-wal`, `-shm` and `-journal` files, to
`moonreel.db.damaged-<unix time>` beside it, and take nothing away when that fails. A
step that is cut off leaves the damaged database, and with it this screen, or the restored
one; never no database. Damage that SQLite finds only later, in a page it had not read at
start, does not lead here. Nothing removes a `damaged` copy but "Delete all data".

## Logs

- Files: `<data>/logs/moonreel.log.YYYY-MM-DD`, one per day, the newest seven kept
  ([G46](17-decisions.md), [03](03-architecture.md#logging)). When the file cannot be
  opened the app runs without a log.
- Each line: UTC time, level, module, message, key-value fields.
- The level of `advanced.log_level` counts for Moonreel's own crates. A library is logged
  only from `warn` up, whatever the setting: at `debug` some of them print whole
  requests.
- Every line is redacted on its way to the file. The home folder becomes `~`. A URL is
  cut to its scheme, host and first path segment, and loses a user name and password.
- At `debug` a search or a show title is written in full, inside a mark (`⟨query:…⟩`,
  `⟨title:…⟩`), and the ID of a show is marked at every level (`⟨show:…⟩`): the
  diagnostics bundle finds them again by the marks.
- Never logged: tokens. A token prints as `<redacted>` wherever one is formatted.
- `debug` ends by itself after 24 hours ([09](09-settings.md#advanced)), also when the
  clock was set back meanwhile.
- A panic is logged at `error` with its message, its place and a backtrace.
- Settings → Advanced has a log viewer (`app_read_log`): the newest 500 entries of
  today's file and the one before, at most the last 2 MB of each, with a level filter
  and Copy. A line without a time belongs to the entry before.

## Diagnostics bundle

`app_export_diagnostics(removeTitles)` asks where, writes
`moonreel-diagnostics-<date>.zip` there and answers `false` when the dialog was closed. The
file is meant to be attached to a public report, so nothing in it may be private. It may
not be saved into a folder of Moonreel's own (`app.export_in_own_folder`). Contents:

| File | Content |
|---|---|
| `summary.txt` | App version, debug or release build, install kind, OS, architecture, WebView version, display server, language setting and system locale, state and version of the data, and whether the stored titles and searches could be read to take them out of the logs. The graphics card is not read yet |
| `tools.json` | Each program as `setup_status` has it: where it was found, version, smallest version needed, path, origin |
| `players.json` | Each back end: available or not, the reason, version, whether it can be controlled, path |
| `settings.json` | Every setting but the internal keys. Switches and numbers as they are; text only where it is one of a fixed set, a key or a colour. A proxy is its scheme and whether it has a sign-in, a program its file name, arguments and the user's own command their number, anything else "set" or "empty" |
| `trackers.json` | Per connected tracker: its name, the state of the account, and whether it has synced. No user name, no client ID, no token |
| `logs/` | The two newest log files, at most the last 2 MB of each |

Each file is written from a struct with named fields, so a field added elsewhere does not
reach it by itself. Without a usable database `settings.json` holds the defaults, which are in
force then. The bundle still has the summary and the logs; what could not be read says
`{"unavailable": "<code>"}`.

Every log line loses, in this order: the searches and, with the box ticked, the titles and
show IDs that a line marks; the server, user and password of a proxy from the settings or the
environment, and what follows `Bearer`, `token=`, `sig=` and the like; the rest of every
URL and the home folder; the name of every server but Moonreel's own and this machine;
every path outside the system's program folders and Moonreel's own; every stored search
and, with the box ticked, every stored title of a show in the database.
A folder of Moonreel's own on a server (`\\server\…`, such as a redirected profile) counts as
outside, because its path names the server and mostly the user.

Before saving, the dialog shows the file list and says that the file holds no passwords or
sign-in tokens and may hold show titles from the log. A checkbox "Remove show titles",
ticked to begin with, replaces the titles and IDs of a show with `<show 1>`, `<show 2>`
and so on, numbered anew in every export, so that one can still see which lines are about
the same show and not which show it is. A title of no known show becomes `<title>`.

## Reporting a problem

Settings → About → "Report a problem" opens the project's issue page in the browser. The
template asks for the diagnostics bundle, what was clicked and what happened. The app
never files anything by itself. The issue tracker's rules
([13](13-legal-and-distribution.md#the-projects-public-face)) are linked from the same
page.
