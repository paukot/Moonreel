# 9. Settings

Every setting Moonreel stores. Keys are the names in the `settings` table
([07](07-data-and-storage.md#settings-storage)); a missing row means the default. The
tables follow the pages of the settings screen
([02](02-screens-and-flows.md#settings)); Privacy and About hold no setting. A test
compares the tables with the registry in `crates/storage/src/settings/registry.rs`, key
by key and default by default.

Rules for all settings:

- A change applies at once, from the next thing that reads the setting. Where it counts
  later, the Notes say when.
- `settings_set` checks type and range in Rust and refuses a bad value with
  `app.setting_invalid`; the page never trusts its own check alone. Two values are also
  checked against the machine: `playback.default_backend` must be a player that can be
  used here, and the program of `players.custom_command` must exist.
- A path is chosen in an OS dialog that Rust opens (`settings_choose_path`) and stored as
  an absolute path. `settings_set` refuses a path, except the empty value that clears it.
- A key marked "set by the host" is refused by `settings_set` whatever the value.
- A row whose key is unknown, or whose value is no longer valid, is ignored and kept, so
  the settings of a newer version survive a downgrade.
- **Reset this page** is on Library, Playback, Players, Trackers, General and Advanced;
  **Reset all settings** is on Advanced. A reset deletes the rows, so that the defaults
  count again. It leaves alone the internal keys, the keys set by the host and unknown
  keys. The keys of Updates go back only with "Reset all settings".
- Some keys do nothing yet. They are listed under
  [Keys without an effect](#keys-without-an-effect).

## Library

| Key | Type | Default | Notes |
|---|---|---|---|
| `library.auto_scan_on_startup` | bool | true | Scan the library folders when Moonreel starts. |
| `library.watch_folders` | bool | true | Watch the library folders, strictly read-only, for media files that appear or go. |
| `library.auto_add` | bool | true | Add a show to Watching when its first episode is marked watched. |
| `library.auto_complete` | bool | true | Move a show to Completed when the last episode of a finished show is watched. |
| `library.continue_days` | 30–365 | 180 | How far back "Continue watching" looks. |
| `notifications.new_episodes` | bool | false | A desktop notification when a show on Watching airs a new episode, by AniList's schedule ([08](08-metadata-and-trackers.md#airing-and-notifications)). |

Also on this page, and no setting: the library folders (`library_roots`,
[07](07-data-and-storage.md#schema)), "Scan folders", "Export library" and "Import
library".

## Playback

| Key | Type | Default | Notes |
|---|---|---|---|
| `playback.default_backend` | `embedded`, `mpv`, `vlc`, `syncplay`, `custom` | `embedded` | Only a player that can be used on this machine is accepted. |
| `playback.hardware_decoding` | `auto`, `off` | `auto` | The in-window player only: mpv's `hwdec=auto-safe` or `no`. |
| `playback.pause_on_minimise` | bool | false | Pauses the in-window player when the window is hidden. The page does this, and only while the watch screen is open. |
| `playback.volume` | 0–100 | 100 | The volume a session starts with. A volume changed during a session is written back. |
| `playback.speed` | 0.5–2.0 | 1.0 | The speed a session starts with. |
| `playback.remember_speed` | bool | false | Write a speed changed during a session back to `playback.speed`. |
| `playback.subtitles` | bool | true | Subtitles are shown when a session starts. |
| `playback.subtitle_scale` | 0.5–2.0 | 1.0 | The in-window player and external mpv. |
| `playback.subtitle_color` | hex colour | `#FFFFFF` | `#` and six hex digits. The in-window player and external mpv. |
| `playback.subtitle_outline` | 0–4 | 2 | The in-window player and external mpv (`sub-border-size`). |
| `playback.audio_language` | string | `jpn,ja,jp` | Languages of sound in order of preference (mpv's `alang`). |
| `playback.subtitle_language` | string | `eng,en` | Languages of subtitles in order of preference (mpv's `slang`). |
| `playback.resume` | `ask`, `always`, `never` | `ask` | What happens when an episode has a stored position ([05](05-player.md#resume-watched-and-next-the-rules)). |
| `playback.watched_threshold` | 50–95 (percent) | 85 | The share of an episode after which it counts as watched. |
| `playback.seek_small` | 1–30 (seconds) | 5 | `Left` and `Right`, and left and right on a controller. |
| `playback.seek_large` | 5–120 (seconds) | 10 | `Alt+Left` and `Alt+Right`, and the triggers of a controller. |
| `playback.auto_next` | bool | true | Offer the next episode when one ends. |
| `playback.auto_next_seconds` | 0–30 | 10 | The countdown. 0 starts the next episode at once. |
| `playback.skip_times` | bool | true | Off: nothing is asked of AniSkip. Segments from a file's own chapters are still offered ([05](05-player.md#skip-segments-aniskip)). |
| `playback.auto_skip_intro` | bool | false | Skip an opening without asking. |
| `playback.auto_skip_outro` | bool | false | Skip an ending without asking. |
| `playback.auto_skip_recap` | bool | false | Skip a recap without asking. |

## Players

| Key | Type | Default | Notes |
|---|---|---|---|
| `playback.embedded_load_mpv_conf` | bool | false | The in-window player reads the user's `mpv.conf` ([G19](17-decisions.md)). Counts from the next start of Moonreel. |
| `playback.embedded_disabled_reason` | string or null | null | Set by the host. Nothing sets it yet. |
| `players.mpv_path` | path or empty | empty | Empty: the `mpv` found on this machine. |
| `players.mpv_flatpak` | bool | false | Use the Flatpak of mpv (`io.mpv.Mpv`), and only that one. |
| `players.mpv_extra_args` | list of strings | `[]` | Options added to external mpv's command line. Each entry is one option that begins with `-`. |
| `players.mpv_key_skip` | mpv key name | `TAB` | Skips a segment in external mpv's own window. |
| `players.mpv_key_next` | mpv key name | `Shift+n` | Plays the next episode in external mpv's own window. |
| `players.mpv_key_cancel_next` | mpv key name | `ESC` | Stops the countdown to the next episode in external mpv's own window. |
| `players.vlc_path` | path or empty | empty | Empty: the VLC found on this machine. |
| `players.syncplay_path` | path or empty | empty | Empty: the Syncplay found on this machine. |
| `players.custom_name` | string | `Custom` | The name of the user's own player wherever players are listed. Not blank. |
| `players.custom_command` | list of strings | `[]` | The program and its arguments, with placeholders ([05](05-player.md#launch-only-back-ends-vlc-syncplay-custom)). Empty: there is no such player. |

Also on this page, and no setting: the list of players found, and "Re-scan players".

## Trackers

| Key | Type | Default | Notes |
|---|---|---|---|
| `trackers.push_on_watch` | bool | true | Send progress to the connected trackers when an episode was watched. What is changed by hand is always sent ([08](08-metadata-and-trackers.md#what-waits)). |
| `trackers.sync_scores` | bool | true | Scores are part of a sync. |
| `trackers.sync_notes` | bool | false | Notes are part of a sync, both ways. Off, they stay on this computer: they may be private ([08](08-metadata-and-trackers.md#what-a-sync-compares)). |
| `trackers.primary` | `anilist`, `mal` | `anilist` | Whose way of writing scores the app uses, where both trackers are connected. With one, it is that one. |
| `trackers.pull_interval_min` | 15–240 | 30 | Minutes between two syncs in the background. Counts from the next round. |
| `trackers.anilist_client_id` | string or empty | empty | A client of the user's own at AniList. One word. Empty means the built-in one ([08](08-metadata-and-trackers.md#client-identifiers)). |
| `trackers.mal_client_id` | string or empty | empty | As above, at MyAnimeList. |

The accounts are no setting: they are rows of `tracker_accounts`, and their tokens are
in the keychain ([07](07-data-and-storage.md#secrets)).

## General

| Key | Type | Default | Notes |
|---|---|---|---|
| `ui.language` | `system` or a language tag | `system` | `system` follows the language of the OS where there is a translation, and is English otherwise ([14](14-i18n-and-accessibility.md#choosing-the-language)). |
| `ui.theme` | `dark`, `light`, `system` | `dark` | `system` follows the OS. |
| `ui.title_language` | `english`, `romaji`, `native` | `english` | Which title a show is listed under ([G22](17-decisions.md), [08](08-metadata-and-trackers.md#titles)). |
| `ui.text_scale` | 90–150 (percent, steps of 10) | 100 | Scales the root font size. |
| `ui.reduce_motion` | `system`, `on`, `off` | `system` | [14](14-i18n-and-accessibility.md#accessibility) |
| `ui.start_screen` | `home`, `library`, `discover`, `watchlist` | `home` | The screen Moonreel opens with. `discover` is Browse. Read once, at the start. |
| `home.rows` | list of `{ row, shown }` | `[]` | The rows of [Home](02-screens-and-flows.md#home) as the user has arranged them, each at most once. A hidden row keeps its place. A row that is not in the list is shown, after those that are, in the order of 02: empty is that order with every row. |
| `search.remember` | bool | true | Keep recent searches. Off: none is stored; those stored stay until they are cleared. |
| `ui.controller_mode` | `auto`, `on`, `off` | `auto` | [14](14-i18n-and-accessibility.md#input-modes) |
| `ui.controller_remote` | `auto`, `on`, `off` | `auto` | A controller steers external mpv while its window is in front. `auto`: only in Steam's Gaming Mode. |
| `ui.gamepad_glyphs` | `auto`, `xbox`, `playstation`, `nintendo`, `steamdeck` | `auto` | Which buttons the hint bar draws. No effect yet. |

## Updates

| Key | Type | Default | Notes |
|---|---|---|---|
| `updates.app_auto_check` | bool | true | Look for a new version without being asked. Installing always needs a click ([12](12-updates.md)). |
| `updates.channel` | `stable`, `beta` | `stable` (`beta` in pre-1.0 builds) | Which versions to look for. |
| `updates.skipped_version` | string or null | null | Set by the host: "Skip this version". |

## Advanced

| Key | Type | Default | Notes |
|---|---|---|---|
| `network.proxy` | URL or empty | empty | `http://`, `https://` or `socks5://`, for every request Moonreel makes itself. Empty: the proxy variables of the environment. Counts from the next request. |
| `storage.image_cache_mb` | 100–5000 | 500 | How much disk the picture cache may take ([07](07-data-and-storage.md#caches-and-their-limits)). |
| `advanced.log_level` | `error`, `warn`, `info`, `debug` | `info` | `debug` goes back to `info` by itself after 24 hours ([10](10-errors-and-recovery.md#logs)). |

Also on this page, and no setting: "Show log", "Open logs folder", "Export diagnostics",
"Clear image cache", "Clear metadata cache", "Reset all settings" and "Delete all data"
([07](07-data-and-storage.md#reset-and-uninstall)).

## Keys without a control

In the registry, and on no settings page. Each is put back by the reset of the page named.

| Key | Type | Default | Notes |
|---|---|---|---|
| `search.exact` | bool | false | General. Whether "Exact match" on Browse starts ticked for a text. Ticking it there changes the address, not this setting. |
| `playback.mode` | `sub`, `dub` | `sub` | Playback. Sent along when playback starts and written beside each stored position and history row; no file is chosen by it ([05](05-player.md#fields-without-an-effect)). |
| `playback.quality` | `best`, `worst`, `1080`, `720`, `480`, `360` | `best` | Playback. Sent along when playback starts and kept; a file on disk has one resolution. |

These keys of version 0.1 have left the registry with the engine and the download queue
([G73](17-decisions.md)). A database that still holds them opens as before: their rows
are ignored and kept, as every unknown key is.

- Every key that began with `downloads.`: `folder`, `temp_dir`, `ytdlp_path`, `ffmpeg_path`,
  `template`, `quality`, `subtitles`, `parallel`, `fragments`, `speed_limit`,
  `min_free_space`, `retries`, `on_close`, `prevent_sleep`, and the internal `queue_paused`
  and `last_rescan`.
- Every key that began with `engine.`: `auto_update`, `pinned_pack`,
  `use_curl_impersonate`, `curl_impersonate_path`, `manifest_interval_h`, and the internal
  `last_manifest_check`.
- `library.anicli_writeback`, `notifications.download_finished` and the internal
  `setup.anicli_import_offered`.

## Internal keys

Stored in the same table, never shown as controls, and touched by no reset.
`settings_get_all` does not return them.

| Key | Meaning |
|---|---|
| `setup.completed` | First-run setup is finished |
| `setup.notice_accepted_at` | When the first-run notice was accepted. Nothing goes online before it |
| `advanced.debug_since` | When the log level was last set to `debug`, by which it ends again |
| `ui.host_strings` | The translated strings the host needs outside the page ([14](14-i18n-and-accessibility.md#strings-used-outside-the-page)) |
| `updates.last_app_check` | When Moonreel last looked for a new version |

## Keys without an effect

Stored, checked and reset like every other key, but nothing acts on the value yet.

| Key | State |
|---|---|
| `ui.gamepad_glyphs` | The hint bar always draws the Xbox names |
| `playback.embedded_disabled_reason` | Read when the in-window player is set up; nothing writes it, so it is always null |
| `playback.mode`, `playback.quality` | Sent along by the page; the host reads neither |

## What is deliberately not a setting

| Thing | Why |
|---|---|
| Adult content filter | [G9](17-decisions.md) |
| Telemetry | There is none |
| Automatic app installs | Updates always need a click |
