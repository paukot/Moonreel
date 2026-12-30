// SPDX-License-Identifier: GPL-3.0-or-later
// A player for `npm run dev:mock`: a session that moves by itself, as the host tells it
// (docs/05-player.md). It keeps to the states and events, not to every rule.
import { emit } from '@tauri-apps/api/event';
import type { BackendInfo } from '../bindings/BackendInfo';
import type { CommandError } from '../bindings/CommandError';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { PlaybackRequest } from '../bindings/PlaybackRequest';
import type { PlayerCommand } from '../bindings/PlayerCommand';
import type { PlayerSnapshot } from '../bindings/PlayerSnapshot';
import type { QueueItem } from '../bindings/QueueItem';
import type { ShowPlayback } from '../bindings/ShowPlayback';
import type { EventPayloads } from '../events';
import { catalogFixture, episodesFixture } from './catalog';

export const backendsFixture: BackendInfo[] = [
  { backend: 'mpv', available: true, path: '/usr/bin/mpv', version: '0.42.0', reason: null, control: true, used: true },
  {
    backend: 'vlc',
    available: true,
    path: '/usr/bin/vlc',
    version: '3.0.21',
    reason: null,
    control: false,
    used: false,
  },
  {
    backend: 'syncplay',
    available: false,
    path: null,
    version: null,
    reason: 'not_installed',
    control: false,
    used: false,
  },
];

/** What a scenario has happen to a session. */
export interface PlayerScene {
  /** Ends each session with this error once it has tried to start. */
  fails?: CommandError;
  /** Starts this close to the end, so that the countdown comes soon. */
  nearEnd?: boolean;
}

/** A session in the middle of the second episode of the first show, played by mpv. */
export const playingFixture: PlayerSnapshot = {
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
  title: 'The Lantern Keeper',
  episode: '2',
  mode: 'sub',
  is_local_file: false,
  position: 42,
  duration: 90,
  buffered_until: 60,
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
  start: { seconds: 42 },
  next_offer: null,
  segments: [],
  skip_offer: null,
  has_next: true,
  has_previous: true,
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
  queue: [],
  sleep: null,
  ending: null,
};

const DURATION = 90;
/** What every episode of the mocks has to skip. */
const SEGMENTS: PlayerSnapshot['segments'] = [
  { kind: 'op', start: 5, end: 25 },
  { kind: 'ed', start: 70, end: 90 },
];
const offered = (position: number) =>
  SEGMENTS.find(({ start, end }) => position >= start && position < end - 1) ?? null;
const STEP_MS = 700;
const COUNTDOWN = 8;
const ASKS_FOR = 30_000;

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

/** What answers the page's commands at this moment. */
function hostNow(): unknown {
  return (window as unknown as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__?.invoke;
}

function neighbour(episode: EpisodeNumber, step: number): EpisodeNumber | undefined {
  const at = episodesFixture.indexOf(episode);
  return at < 0 ? undefined : episodesFixture[at + step];
}

/** The answers to the `player_*` commands, around one session. */
export function playerMock(scene: PlayerScene = {}) {
  let session: PlayerSnapshot | null = null;
  let sessions = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** The episodes of the range that is being played. Empty without one. */
  let range: EpisodeNumber[] = [];
  let entries = 0;

  const change = (patch: Partial<PlayerSnapshot>) => {
    if (!session) return;
    const before = session.skip_offer?.kind;
    session = { ...session, ...patch };
    const plays = session.state === 'playing' || session.state === 'paused';
    session.skip_offer = plays ? offered(session.position) : null;
    tell('moonreel://player/state', session);
    if (session.skip_offer && session.skip_offer.kind !== before)
      tell('moonreel://player/skip-offer', session.skip_offer);
  };
  const after = (ms: number, then: () => void) => {
    clearTimeout(timer);
    const host = hostNow();
    // Once the mocks are set up again, their own player answers and this one falls silent.
    timer = setTimeout(() => hostNow() === host && then(), ms);
  };
  const stop = (ending: PlayerSnapshot['ending'] = null) => {
    clearTimeout(timer);
    change({
      state: 'idle',
      capabilities: NOTHING,
      next_offer: null,
      asks_if_watched: false,
      queue: [],
      sleep: null,
      ending,
    });
  };

  /** The one after this: the next of the range, where one is being played. */
  const following = (episode: EpisodeNumber) =>
    range.length > 0 ? range[range.indexOf(episode) + 1] : neighbour(episode, 1);

  const run = () =>
    after(1000, () => {
      if (!session) return;
      const position = Math.min(session.position + session.speed, DURATION);
      change({ position, start: { seconds: position }, buffered_until: Math.min(position + 20, DURATION) });
      if (position < DURATION) run();
      else end();
    });

  const end = () => {
    if (!session) return;
    if (session.anilist_id !== null)
      tell('moonreel://library/changed', { anilist_id: session.anilist_id, finished: false });
    if (session.sleep === 'episode') return stop('asleep');
    const queued = session.queue[0];
    const next = queued?.item.episode ?? following(session.episode);
    if (next === undefined) return stop('finished');
    const offer = { episode: next, seconds: COUNTDOWN, queued: queued?.item ?? null };
    change({ state: 'ended', next_offer: offer });
    tell('moonreel://player/next-offer', offer);
    after(COUNTDOWN * 1000, () => (queued ? openQueued(queued.id) : open(next, 0)));
  };
  const openQueued = (id: number) => {
    const at = session?.queue.findIndex((one) => one.id === id) ?? -1;
    if (!session || at < 0) return;
    const { show, title, episode } = session.queue[at]!.item;
    change({
      queue: session.queue.slice(at + 1),
      anilist_id: 'anilist' in show ? show.anilist : null,
      title,
    });
    open(episode, 0);
  };
  const enqueue = (items: readonly QueueItem[], first: boolean) => {
    if (!session) return;
    const added = items.map((item) => ({ id: ++entries, item }));
    change({ queue: first ? [...added, ...session.queue] : [...session.queue, ...added] });
  };

  const open = (episode: EpisodeNumber, position: number) => {
    change({
      state: 'resolving',
      episode,
      position,
      start: { seconds: position },
      next_offer: null,
      duration: null,
      buffered_until: null,
      segments: [],
      paused: false,
      error: null,
      has_next: neighbour(episode, 1) !== undefined,
      has_previous: neighbour(episode, -1) !== undefined,
    });
    after(STEP_MS, () => {
      if (scene.fails) return change({ state: 'error', capabilities: NOTHING, error: scene.fails });
      change({ state: 'loading' });
      after(STEP_MS, () => {
        // A player that is only started says nothing further.
        if (session?.backend !== 'mpv') return change({ state: 'playing', duration: null });
        change({ state: 'playing', capabilities: MPV, duration: DURATION, segments: SEGMENTS });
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
  /** Plays an episode that the user chose. As in the host, one outside the range ends it. */
  const choose = (episode: EpisodeNumber) => {
    if (!range.includes(episode)) {
      range = [];
      change({ range: null });
    }
    open(episode, 0);
  };
  const openNeighbour = (step: number) => {
    const episode = session && neighbour(session.episode, step);
    if (episode) choose(episode);
  };

  const command = (wanted: PlayerCommand) => {
    if (!session || session.state === 'idle') return;
    if (session.state === 'error') {
      // Stop reads the error.
      if (wanted === 'stop') change({ state: 'idle', error: null });
      return;
    }
    if (session.backend !== 'mpv') {
      // All that can be done with one that was only started is to end it, and then the host
      // asks what it cannot know.
      clearTimeout(timer);
      if (session.asks_if_watched) {
        if (typeof wanted === 'object' && 'answer_watched' in wanted) {
          if (wanted.answer_watched && session.anilist_id !== null)
            tell('moonreel://library/changed', { anilist_id: session.anilist_id, finished: false });
          stop();
        }
      } else if (wanted === 'stop') {
        if (session.state !== 'playing') return stop();
        change({ state: 'ended', asks_if_watched: true });
        // No answer means no.
        after(ASKS_FOR, () => stop());
      }
      return;
    }
    if (typeof wanted === 'string') {
      const plain = {
        pause: () => pause(true),
        resume: () => pause(false),
        toggle_pause: () => pause(!session?.paused),
        next: () => {
          const queued = session?.queue[0];
          if (queued) openQueued(queued.id);
          else openNeighbour(1);
        },
        previous: () => openNeighbour(-1),
        replay: () => seek(0),
        skip_segment: () => {
          const offer = session?.skip_offer;
          if (!offer) return;
          if (offer.end >= DURATION - 5) end();
          else seek(offer.end);
        },
        cancel_auto_next: () => {
          if (session?.state === 'ended') stop();
        },
        queue_clear: () => {
          change({ queue: [] });
        },
        frame_step: () => pause(true),
        frame_back_step: () => pause(true),
        ab_loop: () => undefined,
        screenshot: () => undefined,
        refresh_stats: () => undefined,
        stop: () => stop(),
      } satisfies Record<Extract<PlayerCommand, string>, () => void>;
      plain[wanted]();
    } else if ('seek_to' in wanted) seek(wanted.seek_to);
    else if ('seek_by' in wanted) seek(session.position + wanted.seek_by);
    else if ('set_volume' in wanted) change({ volume: wanted.set_volume });
    else if ('set_muted' in wanted) change({ muted: wanted.set_muted });
    else if ('set_speed' in wanted) change({ speed: wanted.set_speed });
    else if ('set_subtitles_visible' in wanted) change({ subtitles_visible: wanted.set_subtitles_visible });
    else if ('set_quality' in wanted) change({ quality_wanted: wanted.set_quality });
    else if ('play_episode' in wanted) choose(wanted.play_episode);
    else if ('queue_next' in wanted) enqueue(wanted.queue_next, true);
    else if ('queue_last' in wanted) enqueue(wanted.queue_last, false);
    else if ('queue_play' in wanted) openQueued(wanted.queue_play);
    else if ('queue_remove' in wanted) change({ queue: session.queue.filter((one) => one.id !== wanted.queue_remove) });
    else if ('set_sleep_timer' in wanted) change({ sleep: wanted.set_sleep_timer });
  };

  return {
    player_list_backends: () => backendsFixture,
    player_state: () => session,
    player_play: ({ request }: Record<string, unknown>) => {
      const { show, title, episode, mode, quality, start, backend, queue: wanted_queue } = request as PlaybackRequest;
      sessions += 1;
      range = wanted_queue ?? [];
      // What waits and the timer outlive the episode that another play takes the place of.
      const before = session && session.state !== 'idle' && session.state !== 'error' ? session : undefined;
      session = {
        session_id: sessions,
        backend: backend ?? 'mpv',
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
        quality_wanted: quality,
        start,
        next_offer: null,
        segments: [],
        skip_offer: null,
        has_next: false,
        has_previous: false,
        asks_if_watched: false,
        range: range.length > 0 ? { first: range[0]!, last: range.at(-1)! } : null,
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
        queue: before?.queue ?? [],
        sleep: before?.sleep ?? null,
        ending: null,
      };
      const saved = catalogFixture(show).episodes.find((row) => row.episode === episode)?.resume_at;
      const wanted = typeof start === 'object' ? start.seconds : start === 'resume' ? (saved ?? 0) : 0;
      open(episode, scene.nearEnd ? DURATION - 5 : wanted);
      return sessions;
    },
    player_command: ({ command: wanted }: Record<string, unknown>) => {
      command(wanted as PlayerCommand);
      return null;
    },
    player_pick_subtitle: () => false,
    player_show_playback: (): ShowPlayback | null => null,
    player_forget_playback: () => null,
  };
}
