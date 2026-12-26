// SPDX-License-Identifier: GPL-3.0-or-later
// The states the screens have to show, chosen by `?mock=` in `npm run dev:mock` and by name
// in the screen tests (docs/19, Running the interface without the host).
import type { CommandError } from '../bindings/CommandError';
import type { EngineStatus } from '../bindings/EngineStatus';
import type { WantedShow } from '../bindings/WantedShow';
import type { Answers } from '.';
import { catalogFixture } from './catalog';
import { engineStatusFixture, searchFixture } from './engine';
import type { PlayerScene } from './player';
import { settingsFixture } from './settings';

interface Scenario {
  answers?: Answers;
  player?: PlayerScene;
}

const error = (code: string, params?: CommandError['params'], retryable = false): CommandError => ({
  code,
  params,
  retryable,
});

const status = (change: Partial<EngineStatus>): Answers => {
  const changed = { ...engineStatusFixture, ...change };
  return { engine_status: () => changed };
};

const fails = (answer: CommandError) => () => Promise.reject(answer);
const never = () => new Promise(() => {});

/** What tends to break a layout: titles have no limit, and a source writes them as it likes. */
const TITLES = [
  'The Extraordinarily Long Account of a Lighthouse Keeper Who Never Once Left the Rock, Season 2: The Tide Returns (Director’s Cut)',
  'Supercalifragilisticexpialidocious_and_one_long_unbreakable_name_without_any_space_at_all_anywhere',
  '灯台守の長い長い物語そして潮が満ちる夜のこと🌊',
  'نور المنارة في ليلة المد',
  '<b>Tide</b> &amp; **Lines**',
  'J',
  '',
];

const worst: Answers = {
  engine_search: () =>
    TITLES.map((title, at) => ({
      ...searchFixture[0],
      title,
      anilist_id: at + 1,
      source_ref: { ...searchFixture[0].source_ref, provider: `${at}` },
    })),
  catalog_show: ({ show }) => ({
    ...catalogFixture(show as WantedShow),
    title: TITLES['anilist' in (show as WantedShow) ? (show as { anilist: number }).anilist - 1 : 0],
    episodes: [
      { episode: '1089.5', position: 4324, duration: 8620, watched: false, resume_at: 4324 },
      { episode: '1088', position: 8600, duration: 8620, watched: true, resume_at: null },
    ],
  }),
  engine_episodes: () => ['1088', '1089.5', '100000'],
};

export const scenarios = {
  worst: { answers: worst },
  limited: { answers: status({ mode: 'fallback' }) },
  modes: {
    answers: {
      ...status({ mode_scope: 'all' }),
      engine_episodes: ({ mode }) =>
        mode === 'dub' ? Promise.reject(error('engine.no_episodes')) : Promise.resolve(['1', '2']),
    },
  },
  empty: { answers: { engine_search: () => [] } },
  offline: {
    answers: {
      engine_search: fails(error('engine.network', undefined, true)),
      engine_episodes: fails(error('engine.network', undefined, true)),
    },
  },
  slow: { answers: { engine_search: never, engine_episodes: never } },
  unavailable: { answers: { engine_episodes: fails(error('engine.result_shifted')) } },
  unreleased: { answers: { engine_episodes: fails(error('engine.no_episodes')) } },
  long: { answers: { engine_episodes: () => Array.from({ length: 1100 }, (_, at) => String(at + 1)) } },
  'dub-missing': { player: { noDub: true } },
  countdown: { player: { nearEnd: true } },
  'stream-error': { player: { fails: error('player.stream_failed', undefined, true) } },
  'no-player': {
    player: {
      fails: error('player.no_backend', {
        reason: 'not_installed',
        command: 'sudo apt install mpv yt-dlp ffmpeg',
        family: 'debian',
      }),
    },
  },
  quality: {
    answers: { settings_get_all: () => ({ ...settingsFixture, 'playback.quality': '1080' }) },
    player: { qualityFallback: true },
  },
} satisfies Record<string, Scenario>;

export type ScenarioName = keyof typeof scenarios;

/** The parts of the named scenarios, those of a later one over those of an earlier one. */
export function scenario(names: readonly string[]): { answers: Answers; player: PlayerScene } {
  const chosen = names.map((name) => (scenarios as Record<string, Scenario>)[name] ?? {});
  return {
    answers: Object.assign({}, ...chosen.map((one) => one.answers)) as Answers,
    player: Object.assign({}, ...chosen.map((one) => one.player)) as PlayerScene,
  };
}
