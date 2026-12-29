// SPDX-License-Identifier: GPL-3.0-or-later
import type { Licences } from '../bindings/Licences';
import type { LogEntry } from '../bindings/LogEntry';
import type { Page } from '../bindings/Page';
import type { Settings } from '../bindings/Settings';

/** Every setting at its default (docs/09-settings.md). */
export const settingsFixture: Settings = {
  'ui.language': 'system',
  'ui.theme': 'dark',
  'ui.title_language': 'english',
  'ui.text_scale': 100,
  'ui.controller_mode': 'auto',
  'ui.controller_remote': 'auto',
  'ui.gamepad_glyphs': 'auto',
  'ui.reduce_motion': 'system',
  'ui.start_screen': 'home',
  'search.exact': false,
  'search.remember': true,
  'playback.default_backend': 'embedded',
  'playback.mode': 'sub',
  'playback.quality': 'best',
  'playback.resume': 'ask',
  'playback.watched_threshold': 85,
  'playback.auto_next': true,
  'playback.auto_next_seconds': 10,
  'playback.auto_skip_intro': false,
  'playback.auto_skip_outro': false,
  'playback.auto_skip_recap': false,
  'playback.skip_times': true,
  'playback.subtitles': true,
  'playback.subtitle_scale': 1,
  'playback.subtitle_color': '#FFFFFF',
  'playback.subtitle_outline': 2,
  'playback.audio_language': 'jpn,ja,jp',
  'playback.subtitle_language': 'eng,en',
  'playback.volume': 100,
  'playback.speed': 1,
  'playback.remember_speed': false,
  'playback.seek_small': 5,
  'playback.seek_large': 10,
  'playback.pause_on_minimise': false,
  'playback.hardware_decoding': 'auto',
  'players.mpv_path': '',
  'players.mpv_flatpak': false,
  'players.mpv_extra_args': [],
  'players.vlc_path': '',
  'players.syncplay_path': '',
  'players.custom_name': 'Custom',
  'players.custom_command': [],
  'players.mpv_key_skip': 'TAB',
  'players.mpv_key_next': 'Shift+n',
  'players.mpv_key_cancel_next': 'ESC',
  'playback.embedded_load_mpv_conf': false,
  'playback.embedded_disabled_reason': null,
  'downloads.folder': '/home/user/Videos/Moonreel',
  'downloads.temp_dir': '',
  'downloads.ytdlp_path': '',
  'downloads.ffmpeg_path': '',
  'downloads.template': '{title}/{title} Episode {episode}.mp4',
  'downloads.quality': 'best',
  'downloads.subtitles': 'embed',
  'downloads.parallel': 2,
  'downloads.fragments': 8,
  'downloads.speed_limit': 0,
  'downloads.min_free_space': 2,
  'downloads.retries': 3,
  'downloads.on_close': 'ask',
  'downloads.prevent_sleep': true,
  'library.auto_scan_on_startup': true,
  'library.watch_folders': true,
  'library.auto_add': true,
  'library.auto_complete': true,
  'library.anicli_writeback': false,
  'library.continue_days': 180,
  'trackers.pull_interval_min': 30,
  'trackers.sync_scores': true,
  'trackers.push_on_watch': true,
  'trackers.anilist_client_id': '',
  'trackers.mal_client_id': '',
  'notifications.download_finished': true,
  'notifications.new_episodes': false,
  'engine.auto_update': true,
  'engine.pinned_pack': null,
  'engine.use_curl_impersonate': 'auto',
  'engine.curl_impersonate_path': '',
  'engine.manifest_interval_h': 6,
  'updates.app_auto_check': true,
  'updates.channel': 'beta',
  'updates.skipped_version': null,
  'network.proxy': '',
  'storage.image_cache_mb': 500,
  'advanced.log_level': 'info',
};

/** The page of the settings screen that a key is on, as the host has it (docs/09). */
function pageOf(key: keyof Settings): string {
  const [prefix] = key.split('.');
  if (key.startsWith('playback.embedded_')) return 'players';
  if (key === 'notifications.new_episodes') return 'library';
  if (prefix === 'ui' || prefix === 'search') return 'general';
  if (prefix === 'network' || prefix === 'storage') return 'advanced';
  return prefix ?? '';
}

/** As `settings_reset`: one page, or all of them, without what only the host changes. */
export function resetPage(settings: Settings, page?: Page): Settings {
  const keys = (Object.keys(settings) as (keyof Settings)[]).filter(
    // The held version of the engine goes only with every page.
    (key) =>
      (!page || (pageOf(key) === page && key !== 'engine.pinned_pack')) && key !== 'playback.embedded_disabled_reason',
  );
  return { ...settings, ...Object.fromEntries(keys.map((key) => [key, settingsFixture[key]])) };
}

/** As `app_licences` answers. */
export const licencesFixture: Licences = {
  packages: [
    { name: 'ani-cli', version: '5.2.4', licence: 'GPL-3.0-or-later', texts: [0] },
    { name: 'react', version: '19.3.1', licence: 'MIT', texts: [1] },
    { name: 'serde', version: '1.0.229', licence: 'MIT OR Apache-2.0', texts: [1, 2] },
  ],
  texts: ['GNU GENERAL PUBLIC LICENSE\nVersion 3\n', 'MIT License\n', 'Apache License\nVersion 2.0\n'],
  licence: 'GNU GENERAL PUBLIC LICENSE\nVersion 3, 29 June 2007\n',
};

/** As `app_read_log` answers, the newest first. */
export const logFixture: LogEntry[] = [
  {
    at: 1_798_380_002,
    level: 'debug',
    module: 'moonreel_tools::process',
    text: 'program="ani-cli" args=["⟨query:an example⟩"]',
  },
  { at: 1_798_380_001, level: 'warn', module: 'moonreel_catalog::images', text: 'a picture could not be kept' },
  { at: 1_798_380_000, level: 'info', module: 'moonreel_desktop_lib', text: 'Moonreel started version="0.1.0"' },
  {
    at: 1_798_293_600,
    level: 'error',
    module: 'moonreel_desktop_lib::logging',
    text: 'panicked message="no message"\n   0: std::backtrace',
  },
];
