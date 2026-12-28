> **2026-12-28 Local-Library Pivot:** Settings under `engine.*`, `downloads.*`,
> `tools.*`, `playback.mode`, `playback.quality`, `search.exact`, `library.anicli_writeback`
> and `notifications.downloads` are retired. New settings under `library.*` configure
> `library.auto_scan_on_startup` (bool, default `true`) alongside the `library_roots`
> table, and `ui.start_screen` accepts `home`, `library`, `discover`, or `watchlist`.

# 9. Settings

Every setting Moonreel has. Keys are the names stored in the `settings` table
([07](07-data-and-storage.md#settings-storage)); a missing row means the default.
Unknown keys are ignored and kept, so a newer version's settings survive a downgrade.

Rules for all settings:

- A change applies immediately. Where a restart or a new session is needed, the UI says
  so next to the control, or once for a group of settings it holds for.
- `settings_set` validates type and range in Rust and rejects bad values with
  `app.setting_invalid`; the frontend never trusts its own validation alone.
- Paths are chosen through the OS dialog (opened by Rust) and stored as absolute paths.
  `settings_set` refuses them, except the empty value that clears an optional path. A chosen
  program is stored only if it answers as that player: its version check for mpv and VLC, in
  which it names itself, a file that can be run for the rest. One that is gone or stops working later is said beside
  the row.
- A value that cannot work on this computer is refused like a wrong one: a player that was
  not found, a custom command whose program cannot be run, a key mpv does not know.
- A refused value is said beside its control, which goes back to what is stored. Where the
  control has gone, or goes with the very click that wrote the value, a toast says why. So
  does a write that fails for another reason. Writes go one after another, also across a
  change of page. A text field writes when it is left or Enter is pressed, not at every key;
  another window taking the focus does not leave it. Ctrl+Q writes an open field before it
  quits. Closing the window by its button does not: what was typed and not yet written is
  dropped.
- `settings_set` also refuses what the host sets itself: the internal keys, the keys marked
  "Internal" and `engine.pinned_pack`.
- Each page with settings has "Reset this page". Advanced has "Reset all settings". Neither
  touches the [internal keys](#internal-keys), the keys the host sets itself or keys this
  version does not know. `engine.pinned_pack` stays on "Reset this page" and goes with
  "Reset all settings", back to automatic, which looks for the newest pack at once, as taking
  the pin away on the Engine page does. A change of the pack that is under way at that moment
  ends first, and its pin goes too. The reset is answered once the settings are written and
  applied: the pin and the look for the pack are seen to beside it, and what fails there is
  logged. A reset asks first where it would drop something that is hard to type again: extra mpv
  arguments, the custom command, a chosen program, the proxy. "Reset all settings" always
  asks.

## General

| Key | Type | Default | Notes |
|---|---|---|---|
| `ui.language` | `system` or a language tag | `system` | Follows the OS language when a translation exists, else English. Changes without restart. |
| `ui.theme` | `dark`, `light`, `system` | `dark` | `system` follows the OS. |
| `ui.title_language` | `english`, `romaji`, `native` | `english` | Which show title is displayed. Falls back English → romaji → native. Also used for download file names. |
| `ui.text_scale` | 90–150 (percent, steps of 10) | 100 | Scales the root font size. |
| `ui.controller_mode` | `auto`, `on`, `off` | `auto` | [02](02-screens-and-flows.md#controller-mode) |
| `ui.controller_remote` | `auto`, `on`, `off` | `auto` | Let the controller drive an external mpv session while Moonreel's window is not in front ([14](14-i18n-and-accessibility.md#input-modes)). `auto` means on only in Steam's Gaming Mode. |
| `ui.gamepad_glyphs` | `auto`, `xbox`, `playstation`, `nintendo`, `steamdeck` | `auto` | Hint-bar button pictures. |
| `ui.reduce_motion` | `system`, `on`, `off` | `system` | [14](14-i18n-and-accessibility.md#accessibility) |
| `ui.start_screen` | `home`, `watchlist`, `downloads` | `home` | Read once, when the app starts. `downloads` opens the queue. |
| `search.exact` | bool | false | Default of the Exact match toggle. Moonreel applies ani-cli's own rule itself ([04](04-engine-ani-cli.md#exact-match)). |
| `search.remember` | bool | true | Keep recent searches. |

## Playback

| Key | Type | Default | Notes |
|---|---|---|---|
| `playback.default_backend` | `embedded`, `mpv`, `vlc`, `syncplay`, `custom` | `mpv` | `embedded` becomes the default with the in-window player ([05](05-player.md#which-back-end-a-play-uses)). Only available back ends can be chosen. A stored one that has gone is kept, and the row says which is used instead. |
| `playback.mode` | `sub`, `dub` | `sub` | Default version for play, search and downloads. |
| `playback.quality` | `best`, `worst`, `1080`, `720`, `480`, `360` | `best` | |
| `playback.resume` | `ask`, `always`, `never` | `ask` | |
| `playback.watched_threshold` | 50–95 (percent) | 85 | |
| `playback.auto_next` | bool | true | |
| `playback.auto_next_seconds` | 0–30 | 10 | 0 starts the next episode at once. |
| `playback.auto_skip_intro` | bool | false | |
| `playback.auto_skip_outro` | bool | false | |
| `playback.auto_skip_recap` | bool | false | |
| `playback.skip_times` | bool | true | Off stops all AniSkip requests and hides skip controls. |
| `playback.subtitles` | bool | true | Subtitles visible by default when a stream has them. |
| `playback.subtitle_scale` | 0.5–2.0 | 1.0 | In-window and external mpv. |
| `playback.subtitle_color` | hex colour | `#FFFFFF` | In-window only. |
| `playback.subtitle_outline` | 0–4 | 2 | In-window only. |
| `playback.volume` | 0–100 | 100 | Remembered between sessions. |
| `playback.speed` | 0.5–2.0 | 1.0 | Not remembered between sessions unless `playback.remember_speed`. |
| `playback.remember_speed` | bool | false | |
| `playback.seek_small` | 1–30 (seconds) | 5 | Arrow keys, D-pad. |
| `playback.seek_large` | 5–120 (seconds) | 10 | `J`/`L`, triggers. |
| `playback.pause_on_minimise` | bool | false | In-window only. |
| `playback.hardware_decoding` | `auto`, `off` | `auto` | Maps to mpv `hwdec=auto-safe` or `no`. In-window only. |

## Players

| Key | Type | Default | Notes |
|---|---|---|---|
| `players.mpv_path` | path or empty | empty | Empty means auto-detected. |
| `players.mpv_flatpak` | bool | false | Use `flatpak run io.mpv.Mpv` (Linux), also where another mpv is found. Without it, the Flatpak is used only where no other mpv is found, and the AppImage's own mpv only where the Flatpak is not there either; the setting is never written for the user. |
| `players.mpv_extra_args` | list of strings | `[]` | Added to the external mpv command line, one argument per entry. What Moonreel itself needs wins over them. An entry that is not an option is refused, and a stored one is left out ([05](05-player.md#starting)). |
| `players.vlc_path` | path or empty | empty | |
| `players.syncplay_path` | path or empty | empty | |
| `players.custom_name` | string | `Custom` | Label in "Play with…". |
| `players.custom_command` | list of strings | `[]` | Program and arguments with placeholders ([05](05-player.md#launch-only-back-ends-vlc-syncplay-custom)). The program is a full path or a name on `PATH`. Empty hides the back end. |
| `players.mpv_key_skip` | mpv key name | `TAB` | Key bound in external mpv for skipping a segment. A key name is one of `mpv --input-keylist`, or one character, with `Shift+`, `Ctrl+`, `Alt+` or `Meta+` before it. |
| `players.mpv_key_next` | mpv key name | `Shift+n` | Key bound in external mpv for the next episode. |
| `players.mpv_key_cancel_next` | mpv key name | `ESC` | Bound only while the auto-next countdown is showing, so it does not take the key away from mpv the rest of the time. |
| `playback.embedded_load_mpv_conf` | bool | false | [G19](17-decisions.md). Warns that a user config can break the in-window player. |
| `playback.embedded_disabled_reason` | string or null | null | Internal. Set after a crash during in-window start; shown on this page with [Try again]. |

## Downloads

| Key | Type | Default | Notes |
|---|---|---|---|
| `downloads.folder` | path | OS videos folder + `Moonreel` | |
| `downloads.temp_dir` | path or empty | empty | Empty means `<folder>/.moonreel-tmp`. A different volume makes the final move a copy. Holds for jobs that are added from then on. |
| `downloads.ytdlp_path` | path or empty | empty | Set by `setup_choose_path`. Empty means the copy that is found ([11](11-platforms-and-packaging.md#discovery)). |
| `downloads.ffmpeg_path` | path or empty | empty | The same. A working `ffprobe` has to lie beside it. |
| `downloads.template` | string | `{title}/{title} Episode {episode}.mp4` | Rules in [06](06-downloads.md#naming); a value that breaks one is refused. A live example is shown. Holds for jobs that are added from then on. |
| `downloads.quality` | as `playback.quality` | `best` | |
| `downloads.subtitles` | `embed`, `sidecar`, `none` | `embed` | |
| `downloads.parallel` | 1–4 | 2 | |
| `downloads.fragments` | 1–16 | 8 | yt-dlp `-N`: connections per job. ffmpeg has one ([06](06-downloads.md#4-download)). |
| `downloads.speed_limit` | 0 or KiB/s | 0 | 0 means unlimited. For each job as a whole: with `downloads.parallel` jobs at once the total can be that many times as much. yt-dlp limits each connection, so an HLS job gets the figure divided by `downloads.fragments`, and stays below it when fewer connections are busy. Jobs of ffmpeg are not limited ([06](06-downloads.md#4-download)). A change holds from the next start of a job |
| `downloads.min_free_space` | 0–100 (GB of 10⁹ bytes) | 2 | Looked at before a job is started. |
| `downloads.retries` | 0–10 | 3 | |
| `downloads.on_close` | `ask`, `continue`, `pause` | `ask` | |
| `downloads.prevent_sleep` | bool | true | |

## Library

| Key | Type | Default | Notes |
|---|---|---|---|
| `library.auto_add` | bool | true | Add a show to Watching when its first episode is marked watched. |
| `library.auto_complete` | bool | true | Move to Completed when the last episode of a finished show is watched. |
| `library.anicli_writeback` | bool | false | [G7](17-decisions.md). The page explains that it edits ani-cli's own history file. |
| `library.continue_days` | 30–365 | 180 | How far back Continue watching looks. |

Actions on this page (not settings): Import ani-cli history, Export library, Import
library.

## Trackers

| Key | Type | Default | Notes |
|---|---|---|---|
| `trackers.pull_interval_min` | 15–240 | 30 | |
| `trackers.sync_scores` | bool | true | Off: scores are never pushed or pulled. |
| `trackers.push_on_watch` | bool | true | Off: progress is pushed only by "Sync now". |
| `trackers.anilist_client_id` | string or empty | empty | Advanced field "Use my own client ID" ([08](08-metadata-and-trackers.md#client-identifiers)). |
| `trackers.mal_client_id` | string or empty | empty | Same, for MyAnimeList. Copied to `tracker_accounts.client_id` once an account is connected with it. |

Accounts themselves are not settings; they are rows in `tracker_accounts` and entries in
the keychain.

## Notifications

| Key | Type | Default | Notes |
|---|---|---|---|
| `notifications.download_finished` | bool | true | One OS notification per finished batch. |
| `notifications.new_episodes` | bool | false | [G15](17-decisions.md). While the app is open, checks once an hour whether a Watching show has a newly aired episode, using the AniList airing time only. No request goes to the source on a timer ([01](01-product-scope.md#anti-goals)); the notification says the episode has aired, and the source is asked when the user opens the show. |

## Engine

| Key | Type | Default | Notes |
|---|---|---|---|
| `engine.auto_update` | bool | true | Install signed packs automatically ([D11](17-decisions.md)). |
| `engine.pinned_pack` | pack ID or null | null | Set by "Use" on the engine page. |
| `engine.use_curl_impersonate` | `auto`, `off` | `auto` | "Site protection help", a switch on the Tools page. `off` switches off Moonreel's own copy and one chosen by hand. A copy of the system stays in use, because the script finds it by itself, and the page says so. A helper that is there and switched off is called "Switched off", never missing, and no installation is offered while the switch is off. The switch is also in setup step 2, when it was off on arriving there. |
| `engine.curl_impersonate_path` | path or empty | empty | Set by `setup_choose_path`. The file has to have a name the script looks for, and be the one it finds first ([11](11-platforms-and-packaging.md#discovery)). |
| `engine.manifest_interval_h` | 1–48 | 6 | How often the manifest is checked while the app is open. Also checked at start. |

## Updates

Shown on the About page, beside the version and "Check now".

| Key | Type | Default | Notes |
|---|---|---|---|
| `updates.app_auto_check` | bool | true | Check only; installing always needs a click. |
| `updates.channel` | `stable`, `beta` | `stable` (`beta` in pre-1.0 builds) | [12](12-updates.md#the-app) |
| `updates.skipped_version` | string or null | null | Internal: "Skip this version". |

## Advanced

| Key | Type | Default | Notes |
|---|---|---|---|
| `network.proxy` | URL or empty | empty | `http://`, `https://` or `socks5://`. Used by Moonreel's own requests and exported to the engine and download tools as `all_proxy`. Empty means the environment's proxy variables, if any. ffmpeg can use an `http://` proxy only: with another one a download that needs ffmpeg is refused ([06](06-downloads.md#3-choose-the-tool)). |
| `storage.image_cache_mb` | 100–5000 | 500 | |
| `advanced.log_level` | `error`, `warn`, `info`, `debug` | `info` | `debug` writes searches and titles into the log and resets to `info` after 24 h, also across restarts. A clock that was set back ends it as well. |

Actions: Log viewer ([10](10-errors-and-recovery.md#logs)), Open logs folder, Export
diagnostics, Clear image cache, Clear metadata cache, Reset all settings, Delete all
Moonreel data
([07](07-data-and-storage.md#reset-and-uninstall)).

## Internal keys

Stored in the same table, never shown as controls.

| Key | Meaning |
|---|---|
| `setup.completed` | First-run setup finished |
| `setup.anicli_import_offered` | The history import was offered once |
| `setup.notice_accepted_at` | When the first-run notice was accepted |
| `advanced.debug_since` | When the log level was last set to `debug`, by which it ends again |
| `ui.host_strings` | Translated strings the host needs before the page loads ([14](14-i18n-and-accessibility.md#strings-used-outside-the-page)) |
| `engine.last_manifest_check` | When the engine manifest was last asked for and an answer came ([12](12-updates.md)) |
| `updates.last_app_check` | Timestamp |
| `catalog.home_cache` | Cached Home rails with timestamps |
| `downloads.queue_paused` | Queue-wide pause state |
| `downloads.last_rescan` | When the folder was last looked through for files that are gone ([06](06-downloads.md#the-offline-library)) |

Window size and position are not stored here: `tauri-plugin-window-state` keeps them in a
file of its own ([19](19-stack.md#rust)).

## What is deliberately not a setting

| Thing | Why |
|---|---|
| The source site | ani-cli has one source and no option for it |
| Adult content filter | [G9](17-decisions.md) |
| Subtitle or dub language | [G8](17-decisions.md) |
| Telemetry | There is none |
| Automatic app installs | Updates always need a click |
| Engine timeouts and request spacing | Fixed, to protect the source site |
