// SPDX-License-Identifier: GPL-3.0-or-later
// The states the screens have to show, chosen by `?mock=` in `npm run dev:mock` and by name
// in the screen tests (docs/19, Running the interface without the host).
import type { CatalogShow } from '../bindings/CatalogShow';
import type { CommandError } from '../bindings/CommandError';
import type { EngineStatus } from '../bindings/EngineStatus';
import type { MatchedResults } from '../bindings/MatchedResults';
import type { SourceShow } from '../bindings/SourceShow';
import type { WantedShow } from '../bindings/WantedShow';
import type { Answers } from '.';
import { catalogFixture, matchFixture, showInfoFixture } from './catalog';
import { engineStatusFixture, searchFixture } from './engine';
import type { PlayerScene } from './player';
import { settingsFixture } from './settings';

interface Scenario {
  answers?: Answers;
  player?: PlayerScene;
  pictures?: false;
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

/** Everything a show page draws, each as long or as many as it can come. */
function crowded(show: WantedShow): CatalogShow {
  const known = catalogFixture(show);
  const title = TITLES['anilist' in show ? (show.anilist - 1) % TITLES.length : 1];
  const info = known.info ?? showInfoFixture(1, title);
  return {
    ...known,
    title,
    needs_check: true,
    library: { status: 'planning', progress: 0 },
    info: {
      ...info,
      title_english: title,
      title_romaji: title,
      title_native: TITLES[2],
      status: 'RELEASING',
      episodes_total: 100_000,
      duration_min: 1234,
      next_airing_episode: 100_001,
      next_airing_at: Math.floor(Date.now() / 1000) + 3 * 365 * 24 * 60 * 60,
      genres: [
        'Action',
        'Adventure',
        'Comedy',
        'Drama',
        'Fantasy',
        'Mahou Shoujo',
        'Mystery',
        'Psychological',
        'Romance',
        'Sci-Fi',
        'Slice of Life',
        'Supernatural',
      ],
      synopsis: `${'The keeper counts the ships and writes each of them down. '.repeat(30)}\n\n${TITLES[1]}`,
      relations: TITLES.map((related, at) => ({
        anilist_id: at + 11,
        relation: at === 0 ? 'ADAPTATION' : 'SIDE_STORY',
        title_english: related,
        title_romaji: null,
        format: null,
      })),
    },
  };
}

const worst: Answers = {
  history_recent_searches: () => TITLES.filter(Boolean),
  engine_search: () =>
    TITLES.map((title, at) => ({
      ...searchFixture[0],
      title,
      anilist_id: at + 1,
      source_ref: { ...searchFixture[0].source_ref, provider: `${at}` },
    })),
  catalog_show: ({ show }) => ({
    ...crowded(show as WantedShow),
    episodes: [
      { episode: '1089.5', position: 4324, duration: 8620, watched: false, resume_at: 4324 },
      { episode: '1088', position: 8600, duration: 8620, watched: true, resume_at: null },
    ],
  }),
  engine_episodes: () => ['1088', '1089.5', '100000'],
};

const fallback = (title: string, local_id: number): SourceShow => ({
  source_ref: { provider: 'fixture', kind: { type: 'fallback', query: 'harbour', index: local_id, title } },
  title,
  anilist_id: null,
  local_id,
  mal_id: null,
});

/** Results that the source named without an ID: one is guessed, one is of a kind not shown. */
const guessed: Answers = {
  engine_search: () => [...searchFixture, fallback('Harbor Lights', 8), fallback('Harbour After Dark', 9)],
  catalog_match_results: ({ results }): MatchedResults => ({
    complete: true,
    retry_after_s: null,
    results: matchFixture(results as SourceShow[]).results.map((matched) => {
      if (matched.local_id === 9) return { ...matched, outcome: 'hidden' };
      if (matched.local_id !== 8) return matched;
      return {
        ...matched,
        outcome: 'tentative',
        anilist_id: 4,
        confidence: 0.8,
        show: showInfoFixture(4, 'Harbour Lights'),
      };
    }),
  }),
};

const THREE_DAYS_S = 3 * 24 * 60 * 60;

/** A show without an ID has nothing of AniList's to be old. */
const aged = (show: CatalogShow): CatalogShow =>
  show.anilist_id === null ? show : { ...show, stale: true, fetched_at: Math.floor(Date.now() / 1000) - THREE_DAYS_S };

/** AniList cannot be reached: what was cached is shown, and no result can be matched. */
const stale: Answers = {
  catalog_match_results: ({ results }): MatchedResults => ({
    complete: false,
    retry_after_s: null,
    results: matchFixture(results as SourceShow[]).results.map((matched) => ({ ...matched, show: null })),
  }),
  catalog_show: ({ show, refresh }) =>
    refresh ? Promise.reject(error('catalog.network', undefined, true)) : aged(catalogFixture(show as WantedShow)),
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
  guessed: { answers: guessed },
  stale: { answers: stale },
  'identify-fails': { answers: { catalog_identify: fails(error('catalog.not_identified')) } },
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
  'no-pictures': { pictures: false },
  quality: {
    answers: { settings_get_all: () => ({ ...settingsFixture, 'playback.quality': '1080' }) },
    player: { qualityFallback: true },
  },
} satisfies Record<string, Scenario>;

export type ScenarioName = keyof typeof scenarios;

/** The parts of the named scenarios, those of a later one over those of an earlier one. */
export function scenario(names: readonly string[]): { answers: Answers; player: PlayerScene; pictures: boolean } {
  const chosen = names.map((name) => (scenarios as Record<string, Scenario>)[name] ?? {});
  return {
    answers: Object.assign({}, ...chosen.map((one) => one.answers)) as Answers,
    player: Object.assign({}, ...chosen.map((one) => one.player)) as PlayerScene,
    pictures: chosen.every((one) => one.pictures !== false),
  };
}
