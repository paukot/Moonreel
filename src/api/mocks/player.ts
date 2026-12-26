// SPDX-License-Identifier: GPL-3.0-or-later
// A player for `npm run dev:mock`: a session that moves by itself, as the host tells it
// (docs/05-player.md). It keeps to the states and events, not to every rule.
import { emit } from '@tauri-apps/api/event';
import type { BackendInfo } from '../bindings/BackendInfo';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { PlaybackRequest } from '../bindings/PlaybackRequest';
import type { PlayerCommand } from '../bindings/PlayerCommand';
import type { PlayerSnapshot } from '../bindings/PlayerSnapshot';
import type { EventPayloads } from '../events';
import { episodesFixture } from './engine';

export const backendsFixture: BackendInfo[] = [
  { backend: 'mpv', available: true, path: '/usr/bin/mpv', version: '0.42.0', reason: null },
];

const DURATION = 90;
const STEP_MS = 700;
const COUNTDOWN = 8;

const NOTHING: PlayerSnapshot['capabilities'] = {
  control: false,
  position: false,
  seek: false,
  volume: false,
  speed: false,
  subtitles: false,
  quality_switch: false,
  overlay_ui: false,
  mini_player: false,
};
const MPV = {
  ...NOTHING,
  control: true,
  position: true,
  seek: true,
  volume: true,
  speed: true,
  subtitles: true,
  quality_switch: true,
};

function tell<E extends keyof EventPayloads>(event: E, payload: EventPayloads[E]): void {
  void emit(event, payload);
}

function neighbour(episode: EpisodeNumber, step: number): EpisodeNumber | undefined {
  const at = episodesFixture.indexOf(episode);
  return at < 0 ? undefined : episodesFixture[at + step];
}

/** The answers to the `player_*` commands, around one session. */
export function playerMock() {
  let session: PlayerSnapshot | null = null;
  let sessions = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const change = (patch: Partial<PlayerSnapshot>) => {
    if (!session) return;
    session = { ...session, ...patch };
    tell('moonreel://player/state', session);
  };
  const after = (ms: number, then: () => void) => {
    clearTimeout(timer);
    timer = setTimeout(then, ms);
  };
  const stop = () => {
    clearTimeout(timer);
    change({ state: 'idle', capabilities: NOTHING });
  };

  const run = () =>
    after(1000, () => {
      if (!session) return;
      const position = Math.min(session.position + session.speed, DURATION);
      change({ position, buffered_until: Math.min(position + 20, DURATION) });
      if (position < DURATION) run();
      else end();
    });

  const end = () => {
    if (!session) return;
    if (session.anilist_id !== null) tell('moonreel://library/changed', { anilist_id: session.anilist_id });
    const next = neighbour(session.episode, 1);
    if (next === undefined) return stop();
    change({ state: 'ended' });
    tell('moonreel://player/next-offer', { episode: next, seconds: COUNTDOWN });
    after(COUNTDOWN * 1000, () => open(next, 0));
  };

  const open = (episode: EpisodeNumber, position: number) => {
    change({
      state: 'resolving',
      episode,
      position,
      duration: null,
      buffered_until: null,
      paused: false,
      has_next: neighbour(episode, 1) !== undefined,
      has_previous: neighbour(episode, -1) !== undefined,
    });
    after(STEP_MS, () => {
      change({ state: 'loading', quality: '1080p', qualities: ['1080p', '720p'] });
      after(STEP_MS, () => {
        change({ state: 'playing', capabilities: MPV, duration: DURATION });
        run();
      });
    });
  };

  const pause = (paused: boolean) => {
    if (session?.state !== 'playing' && session?.state !== 'paused') return;
    change({ paused, state: paused ? 'paused' : 'playing' });
    if (paused) clearTimeout(timer);
    else run();
  };
  const seek = (to: number) => {
    if (session?.state === 'playing' || session?.state === 'paused')
      change({ position: Math.min(Math.max(to, 0), DURATION) });
  };
  const openNeighbour = (step: number) => {
    const episode = session && neighbour(session.episode, step);
    if (episode) open(episode, 0);
  };

  const command = (wanted: PlayerCommand) => {
    if (!session || session.state === 'idle') return;
    if (typeof wanted === 'string') {
      const plain = {
        pause: () => pause(true),
        resume: () => pause(false),
        toggle_pause: () => pause(!session?.paused),
        next: () => openNeighbour(1),
        previous: () => openNeighbour(-1),
        replay: () => seek(0),
        cancel_auto_next: () => {
          if (session?.state === 'ended') stop();
        },
        stop,
      } satisfies Record<Extract<PlayerCommand, string>, () => void>;
      plain[wanted]();
    } else if ('seek_to' in wanted) seek(wanted.seek_to);
    else if ('seek_by' in wanted) seek(session.position + wanted.seek_by);
    else if ('set_volume' in wanted) change({ volume: wanted.set_volume });
    else if ('set_muted' in wanted) change({ muted: wanted.set_muted });
    else if ('set_speed' in wanted) change({ speed: wanted.set_speed });
    else if ('set_subtitles_visible' in wanted) change({ subtitles_visible: wanted.set_subtitles_visible });
    else if ('play_episode' in wanted) open(wanted.play_episode, 0);
  };

  return {
    player_list_backends: () => backendsFixture,
    player_state: () => session,
    player_play: ({ request }: Record<string, unknown>) => {
      const { show, title, episode, mode, start } = request as PlaybackRequest;
      sessions += 1;
      session = {
        session_id: sessions,
        backend: 'mpv',
        capabilities: NOTHING,
        state: 'resolving',
        anilist_id: 'anilist' in show ? show.anilist : null,
        title,
        episode,
        mode,
        is_local_file: false,
        position: 0,
        duration: null,
        buffered_until: null,
        paused: false,
        volume: 100,
        muted: false,
        speed: 1,
        subtitles_available: true,
        subtitles_visible: true,
        quality: '',
        qualities: [],
        quality_fallback: false,
        has_next: false,
        has_previous: false,
        error: null,
      };
      open(episode, typeof start === 'object' ? start.seconds : 0);
      return sessions;
    },
    player_command: ({ command: wanted }: Record<string, unknown>) => {
      command(wanted as PlayerCommand);
      return null;
    },
  };
}
