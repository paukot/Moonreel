// SPDX-License-Identifier: GPL-3.0-or-later
// The now-playing bar in each of its states, for the gallery. One at a time: there is only
// ever one of it, and it is a landmark of the page.
import { useState } from 'react';
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import { NowPlayingBar, type NowPlayingBarProps } from '../../components/NowPlayingBar';
import { Button } from '../../components/ui/Button';
import type { DATA } from './data';

export function PlayerBars({ data }: { data: (typeof DATA)['demo'] }) {
  const [shown, setShown] = useState(0);
  const playing: PlayerSnapshot = {
    session_id: 1,
    backend: 'mpv',
    capabilities: {
      control: true,
      position: true,
      seek: true,
      volume: true,
      speed: true,
      subtitles: true,
      quality_switch: true,
      overlay_ui: false,
      mini_player: false,
    },
    state: 'playing',
    anilist_id: 1,
    title: data.title,
    episode: data.number,
    mode: 'sub',
    is_local_file: false,
    position: 4324,
    duration: 8620,
    buffered_until: 6000,
    paused: false,
    volume: 80,
    muted: false,
    speed: 1,
    subtitles_available: true,
    subtitles_visible: true,
    quality: '1080p',
    qualities: ['1080p', '720p'],
    quality_fallback: false,
    quality_wanted: 'best',
    start: { seconds: 4324 },
    next_offer: null,
    segments: [
      { kind: 'op', start: 4200, end: 4900 },
      { kind: 'ed', start: 7900, end: 8620 },
    ],
    skip_offer: null,
    has_next: true,
    has_previous: false,
    asks_if_watched: false,
    range: null,
    error: null,
    tracks: [],
    chapters: [],
    audio_delay: 0,
    subtitle_delay: 0,
    subtitle_scale: 1,
    loop_file: false,
    deinterlace: false,
    hwdec_active: true,
    aspect_ratio: '-1',
    video_zoom: 0,
    video_rotate: 0,
    stats: null,
  };
  const failed = (code: string, params?: Record<string, string>): PlayerSnapshot => ({
    ...playing,
    state: 'error',
    error: { code, params, retryable: true },
  });
  const states: Record<string, Partial<NowPlayingBarProps>> = {
    playing: {},
    'in the intro': {
      snapshot: { ...playing, skip_offer: { kind: 'op', start: 4200, end: 4900 } },
    },
    resolving: { snapshot: { ...playing, state: 'resolving' } },
    countdown: { snapshot: { ...playing, state: 'ended' }, offer: { episode: data.number, seconds: 8 } },
    launched: { snapshot: { ...playing, capabilities: { ...playing.capabilities, control: false } } },
    range: { snapshot: { ...playing, range: { first: data.number, last: '24' } } },
    asked: { snapshot: { ...playing, state: 'ended', asks_if_watched: true } },
    error: {
      snapshot: failed('player.stream_failed'),
      onRetry: () => {},
      playWith: [{ backend: 'vlc', name: 'VLC', play: () => {} }],
    },
    'no dub': {
      snapshot: failed('engine.no_sources', { mode: 'dub' }),
      onOtherMode: { mode: 'sub', downloaded: false, play: () => {} },
    },
    'dub away, sub here': {
      snapshot: failed('engine.network', { mode: 'dub' }),
      onOtherMode: { mode: 'sub', downloaded: true, play: () => {} },
      onRetry: () => {},
    },
    'file gone': { snapshot: failed('player.file_missing'), onStream: () => {} },
    'file broken': { snapshot: failed('player.file_failed'), onShowDownloads: () => {} },
    'no player': {
      snapshot: failed('player.no_backend', {
        reason: 'not_installed',
        command: 'sudo apt install mpv yt-dlp ffmpeg',
        family: 'debian',
      }),
    },
  };
  const names = Object.keys(states);

  return (
    <div className="flex w-full flex-col gap-3">
      <div className="flex flex-wrap gap-1">
        {names.map((name, at) => (
          <Button key={name} variant={at === shown ? 'secondary' : 'ghost'} onClick={() => setShown(at)}>
            {name}
          </Button>
        ))}
      </div>
      <NowPlayingBar
        key={names[shown]}
        snapshot={playing}
        showPath="/show/1"
        playerName="mpv"
        onCommand={() => {}}
        onEpisodes={() => {}}
        {...states[names[shown]]}
      />
    </div>
  );
}
