# 9. Settings

Updated on 2026-12-28 for the redesigned local-first Settings screen.

Every setting Moonreel exposes. Keys are the names stored in the `settings` table
([07](07-data-and-storage.md#settings-storage)); a missing row means the default.
Unknown or retired keys are ignored and kept, so a newer version's settings survive a
downgrade.

Rules for all settings:

- A change applies immediately. Where a restart or a new session is needed, the UI says
  so next to the control, or once for a group of settings it holds for.
- `settings_set` validates type and range in Rust and rejects bad values with
  `app.setting_invalid`; the frontend never trusts its own validation alone.
- Paths are chosen through the OS dialog (opened by Rust) and stored as absolute paths.
  `settings_set` refuses them, except the empty value that clears an optional path.
- Each page with settings has **Reset this page**. Advanced has **Reset all settings**.
  Neither touches internal keys or unknown keys.

## Library

| Key | Type | Default | Notes |
|---|---|---|---|
| `library.auto_scan_on_startup` | bool | true | Scan configured local folders automatically when Moonreel opens. |
| `library.watch_folders` | bool | true | Watch configured local folders strictly read-only for new or removed media files. |
| `library.auto_add` | bool | true | Add a show to Watching when its first episode is marked watched. |
| `library.auto_complete` | bool | true | Move to Completed when the last episode of a finished show is watched. |
| `library.continue_days` | 30–365 | 180 | How far back Continue watching looks. |
| `notifications.new_episodes` | bool | false | Notify when a Watching show airs a new episode (AniList schedule). |

Actions on this page: Add library folder, Enable/Disable/Remove folder, Scan now, Export library, Import library.

## Playback

| Key | Type | Default | Notes |
|---|---|---|---|
| `playback.default_backend` | `embedded`, `mpv`, `vlc`, `syncplay`, `custom` | `embedded` | Only available back ends can be chosen. |
| `playback.hardware_decoding` | `auto`, `off` | `auto` | Maps to mpv `hwdec=auto-safe` or `no`. In-window player. |
| `playback.pause_on_minimise` | bool | false | Pause in-window playback when Moonreel is minimised. |
| `playback.volume` | 0–100 | 100 | Remembered between sessions. |
| `playback.speed` | 0.5–2.0 | 1.0 | Default playback speed. |
| `playback.remember_speed` | bool | false | Remember speed changes across sessions. |
| `playback.subtitles` | bool | true | Subtitles visible by default when a file has them. |
| `playback.subtitle_scale` | 0.5–2.0 | 1.0 | In-window and external mpv. |
| `playback.subtitle_color` | hex colour | `#FFFFFF` | In-window player subtitle colour. |
| `playback.subtitle_outline` | 0–4 | 2 | In-window and external mpv subtitle outline thickness. |
| `playback.audio_language` | string | `jpn,ja,jp` | Preferred audio track language codes (`alang`). |
| `playback.subtitle_language` | string | `eng,en` | Preferred subtitle track language codes (`slang`). |
| `playback.resume` | `ask`, `always`, `never` | `ask` | Resume partially watched episodes. |
| `playback.watched_threshold` | 50–95 (percent) | 85 | Percent watched before marking an episode watched. |
| `playback.seek_small` | 1–30 (seconds) | 5 | Arrow keys and D-pad seek step. |
| `playback.seek_large` | 5–120 (seconds) | 10 | `J`/`L` and controller trigger seek step. |
| `playback.auto_next` | bool | true | Offer the next episode at the end of playback. |
| `playback.auto_next_seconds` | 0–30 | 10 | 0 starts the next episode immediately. |
| `playback.skip_times` | bool | true | Off stops all AniSkip requests and hides skip controls. |
| `playback.auto_skip_intro` | bool | false | Skip intro segments automatically. |
| `playback.auto_skip_outro` | bool | false | Skip outro segments automatically. |
| `playback.auto_skip_recap` | bool | false | Skip recap segments automatically. |

## Players

| Key | Type | Default | Notes |
|---|---|---|---|
| `playback.embedded_load_mpv_conf` | bool | false | Load user `mpv.conf` in the in-window player ([G19](17-decisions.md)). |
| `playback.embedded_disabled_reason` | string or null | null | Host-managed. Set if in-window playback crashes on start. |
| `players.mpv_path` | path or empty | empty | Empty means auto-detected. |
| `players.mpv_flatpak` | bool | false | Prefer `flatpak run io.mpv.Mpv` (Linux). |
| `players.mpv_extra_args` | list of strings | `[]` | Extra CLI options passed to external `mpv`. |
| `players.mpv_key_skip` | mpv key name | `TAB` | Skip segment key in external `mpv`. |
| `players.mpv_key_next` | mpv key name | `Shift+n` | Next episode key in external `mpv`. |
| `players.mpv_key_cancel_next` | mpv key name | `ESC` | Cancel auto-next key in external `mpv`. |
| `players.vlc_path` | path or empty | empty | Empty means auto-detected. |
| `players.syncplay_path` | path or empty | empty | Empty means auto-detected. |
| `players.custom_name` | string | `Custom` | Label in "Play with…". |
| `players.custom_command` | list of strings | `[]` | Program and arguments with placeholders. Empty hides the back end. |

Actions on this page: Re-scan players.

## Trackers

| Key | Type | Default | Notes |
|---|---|---|---|
| `trackers.push_on_watch` | bool | true | Push episode progress automatically when marked watched. |
| `trackers.sync_scores` | bool | true | Include show ratings when syncing. |
| `trackers.pull_interval_min` | 15–240 | 30 | Background pull interval in minutes. |
| `trackers.anilist_client_id` | string or empty | empty | Optional user-supplied AniList OAuth client ID. |
| `trackers.mal_client_id` | string or empty | empty | Optional user-supplied MyAnimeList OAuth client ID. |

Accounts themselves live in `tracker_accounts` and the OS keychain / `0600` token store.

## General

| Key | Type | Default | Notes |
|---|---|---|---|
| `ui.language` | `system` or a language tag | `system` | Follows OS language when a translation exists, else English. |
| `ui.theme` | `dark`, `light`, `system` | `dark` | `system` follows the OS. |
| `ui.title_language` | `english`, `romaji`, `native` | `english` | Display title preference (falls back English → romaji → native). |
| `ui.text_scale` | 90–150 (percent, steps of 10) | 100 | Scales the root font size. |
| `ui.reduce_motion` | `system`, `on`, `off` | `system` | [14](14-i18n-and-accessibility.md#accessibility) |
| `ui.start_screen` | `home`, `library`, `discover`, `watchlist` | `home` | Opening screen when Moonreel starts. |
| `search.remember` | bool | true | Keep recent searches. |
| `ui.controller_mode` | `auto`, `on`, `off` | `auto` | Controller UI & spatial navigation mode. |
| `ui.controller_remote` | `auto`, `on`, `off` | `auto` | Drive external `mpv` with a gamepad (`auto` = Steam Gaming Mode only). |
| `ui.gamepad_glyphs` | `auto`, `xbox`, `playstation`, `nintendo`, `steamdeck` | `auto` | Hint-bar button glyphs. |

## Updates (shown on About)

| Key | Type | Default | Notes |
|---|---|---|---|
| `updates.app_auto_check` | bool | true | Check for app updates automatically; installing always requires a click. |
| `updates.channel` | `stable`, `beta` | `stable` (`beta` in pre-1.0 builds) | Release channel. |
| `updates.skipped_version` | string or null | null | Host-managed ("Skip this version"). |

## Advanced

| Key | Type | Default | Notes |
|---|---|---|---|
| `network.proxy` | URL or empty | empty | `http://`, `https://` or `socks5://` for AniList, AniSkip, trackers, and app updates. |
| `storage.image_cache_mb` | 100–5000 | 500 | Disk cache budget for artwork. |
| `advanced.log_level` | `error`, `warn`, `info`, `debug` | `info` | `debug` automatically resets to `info` after 24 h. |

Actions: View log, Open logs folder, Export diagnostics, Clear image cache, Clear metadata cache, Reset all settings, Delete all Moonreel data.

## Retired compatibility keys

Retained in the Rust registry only for storage/update backwards compatibility; hidden from the Settings UI.

| Key | Type | Default | Notes |
|---|---|---|---|
| `search.exact` | bool | false | Retired (`ani-cli`). |
| `playback.mode` | `sub`, `dub` | `sub` | Retired (local files carry their own tracks). |
| `playback.quality` | `best`, `worst`, `1080`, `720`, `480`, `360` | `best` | Retired (local files carry their own resolution). |
| `downloads.folder` | path | OS videos folder + `Moonreel` | Retired. |
| `downloads.temp_dir` | path or empty | empty | Retired. |
| `downloads.ytdlp_path` | path or empty | empty | Retired. |
| `downloads.ffmpeg_path` | path or empty | empty | Retired. |
| `downloads.template` | string | `{title}/{title} Episode {episode}.mp4` | Retired. |
| `downloads.quality` | as `playback.quality` | `best` | Retired. |
| `downloads.subtitles` | `embed`, `sidecar`, `none` | `embed` | Retired. |
| `downloads.parallel` | 1–4 | 2 | Retired. |
| `downloads.fragments` | 1–16 | 8 | Retired. |
| `downloads.speed_limit` | 0 or KiB/s | 0 | Retired. |
| `downloads.min_free_space` | 0–100 (GB of 10⁹ bytes) | 2 | Retired. |
| `downloads.retries` | 0–10 | 3 | Retired. |
| `downloads.on_close` | `ask`, `continue`, `pause` | `ask` | Retired. |
| `downloads.prevent_sleep` | bool | true | Retired. |
| `library.anicli_writeback` | bool | false | Retired. |
| `notifications.download_finished` | bool | true | Retired. |
| `engine.auto_update` | bool | true | Retired. |
| `engine.pinned_pack` | pack ID or null | null | Retired. |
| `engine.use_curl_impersonate` | `auto`, `off` | `auto` | Retired. |
| `engine.curl_impersonate_path` | path or empty | empty | Retired. |
| `engine.manifest_interval_h` | 1–48 | 6 | Retired. |

## Internal keys

Stored in the same table, never shown as controls.

| Key | Meaning |
|---|---|
| `setup.completed` | First-run setup finished |
| `setup.anicli_import_offered` | The history import was offered once |
| `setup.notice_accepted_at` | When the first-run notice was accepted |
| `advanced.debug_since` | When the log level was last set to `debug`, by which it ends again |
| `ui.host_strings` | Translated strings the host needs before the page loads ([14](14-i18n-and-accessibility.md#strings-used-outside-the-page)) |
| `engine.last_manifest_check` | Legacy manifest check timestamp |
| `updates.last_app_check` | Timestamp |
| `catalog.home_cache` | Cached Home rails with timestamps |
| `downloads.queue_paused` | Legacy queue pause state |
| `downloads.last_rescan` | Legacy rescan timestamp |

## What is deliberately not a setting

| Thing | Why |
|---|---|
| Adult content filter | [G9](17-decisions.md) |
| Telemetry | There is none |
| Automatic app installs | Updates always need a click |

