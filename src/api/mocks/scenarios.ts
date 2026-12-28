// SPDX-License-Identifier: GPL-3.0-or-later
// The states the screens have to show, chosen by `?mock=` in `npm run dev:mock` and by name
// in the screen tests (docs/19, Running the interface without the host).
import { emit } from '@tauri-apps/api/event';
import type { Bootstrap } from '../bindings/Bootstrap';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { CommandError } from '../bindings/CommandError';
import type { HistoryItem } from '../bindings/HistoryItem';
import type { HistoryPage } from '../bindings/HistoryPage';
import type { HomeLocal } from '../bindings/HomeLocal';
import type { LibraryFilter } from '../bindings/LibraryFilter';
import type { LibraryList } from '../bindings/LibraryList';
import type { MatchedResults } from '../bindings/MatchedResults';
import type { MessageLevel } from '../bindings/MessageLevel';
import type { ProjectMessage } from '../bindings/ProjectMessage';
import type { ShowInfo } from '../bindings/ShowInfo';
import type { SourceShow } from '../bindings/SourceShow';
import type { WantedShow } from '../bindings/WantedShow';
import type { Answers, AppScene } from '.';
import {
  catalogFixture,
  continueFixture,
  homeShowFixture,
  listingsFixture,
  matchFixture,
  showInfoFixture,
} from './catalog';
import { anicliFixture, libraryEntry } from './library';
import type { PlayerScene } from './player';
import { backendsFixture } from './player';
import { licencesFixture, settingsFixture } from './settings';
import { systemCopiesFixture, type SetupScene } from './setup';
import { appOfferFixture, type AppUpdateScene } from './updates';

interface Scenario {
  answers?: Answers;
  player?: PlayerScene;
  pictures?: false;
  app?: AppScene;
  setup?: SetupScene;
  storage?: StorageScene;
  update?: AppUpdateScene;
}

/** What the start says about data that cannot be used. */
export type StorageScene = Partial<Pick<Bootstrap, 'storage_error' | 'backup_date' | 'app_update'>>;

const { sh, sed, grep, curl } = systemCopiesFixture;
const withoutTools: SetupScene['system'] = { sh, sed, grep, curl };

const error = (code: string, params?: CommandError['params'], retryable = false): CommandError => ({
  code,
  params,
  retryable,
});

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
    library: libraryEntry('planning'),
    info: {
      ...info,
      title_english: title,
      title_romaji: title,
      title_native: TITLES[2],
      banner: true,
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

const local = (): HomeLocal => ({ continue_watching: continueFixture(), planned: [homeShowFixture(5)] });

/** Home with its two halves answered apart. What is on this computer then no longer changes. */
const home = (listings: (refresh: boolean) => unknown, kept: () => unknown = local): Answers => ({
  catalog_home: ({ part, refresh }) => (part === 'local' ? kept() : listings(refresh === true)),
});

const titled = (anilist: number, title: string): ShowInfo => ({
  ...showInfoFixture(anilist, title),
  title_english: title,
  title_romaji: title,
});

const longHome = home(
  () => {
    const list = {
      shows: TITLES.map((title, at) => ({
        ...titled(at + 1, title),
        status: 'RELEASING',
        next_airing_episode: 100_001,
        next_airing_at: Math.floor(Date.now() / 1000) + 3 * 365 * 24 * 60 * 60,
      })),
      fetched_at: Math.floor(Date.now() / 1000),
      stale: false,
    };
    return { season: list, trending: list };
  },
  (): HomeLocal => {
    const shows = TITLES.map((title, at) => ({ anilist_id: at + 1, title, info: titled(at + 1, title) }));
    return {
      continue_watching: shows.map((show, at) => ({
        show,
        episode: at % 2 ? '1089.5' : '100000',
        position: at % 2 ? 0 : 4324,
        duration: at % 2 ? null : 86_200,
        mode: 'sub',
        new: at % 2 === 1,
        listed: true,
        awaited: null,
      })),
      planned: shows,
    };
  },
);

/** The lists and the history with every title and number as long as it can come. */
const longLists: Answers = {
  library_list: ({ filter }): LibraryList => {
    const now = Math.floor(Date.now() / 1000);
    return {
      counts: { watching: 100_000, planning: 100_000, completed: 100_000, paused: 100_000, dropped: 0 },
      entries: TITLES.map((title, at) => ({
        show: { anilist_id: at + 1, title, info: { ...titled(at + 1, title), episodes_total: 100_000 } },
        entry: libraryEntry((filter as LibraryFilter).status, 99_999, {
          score: 100,
          started_on: '2026-09-30',
          finished_on: '2026-09-30',
          rewatches: 100_000,
          notes: title,
        }),
        added_at: now - at,
        last_watched_at: now - at,
        next: '100000',
        started: at % 2 === 0,
        mode: 'sub',
        new: true,
      })),
    };
  },
  history_list: (): HistoryPage => ({
    items: TITLES.map((title, at): HistoryItem => ({
      id: at + 1,
      show: { anilist_id: at + 1, title, info: titled(at + 1, title) },
      episode: at % 2 ? '1089.5' : '100000',
      started_at: Math.floor(Date.now() / 1000) - at * 400 * 24 * 60 * 60,
      seconds_watched: 1_000_000,
      backend: at % 2 ? 'custom' : 'embedded',
      mode: 'sub',
    })),
    next: null,
  }),
};

const worst: Answers = {
  app_licences: () => ({
    ...licencesFixture,
    packages: Array.from({ length: 460 }, (_, at) => ({
      name: at % 7 === 0 ? `a-package-with-a-very-long-name-that-does-not-wrap-on-its-own-${at}` : `package-${at}`,
      version: '10.200.3000-alpha.1',
      licence: 'ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause',
      texts: [1, 2],
    })),
  }),
  ...longHome,
  ...longLists,
  catalog_search_metadata: () => TITLES.map((title, at) => titled(at + 1, title)),
  history_recent_searches: () => TITLES.filter(Boolean),
  catalog_show: ({ show }) => ({
    ...crowded(show as WantedShow),
    episodes: [
      { episode: '1089.5', position: 4324, duration: 8620, watched: false, resume_at: 4324 },
      { episode: '1088', position: 8600, duration: 8620, watched: true, resume_at: null },
    ],
  }),
  history_import_anicli: () => ({
    ...anicliFixture,
    file: `/home/user/${'a-folder-with-a-very-long-name/'.repeat(6)}ani-hsts`,
    shows: 100_000,
    added: 90_000,
    updated: 9_000,
    unchanged: 1_000,
    episodes: 1_234_567,
    skipped: Array.from({ length: 5000 }, (_, at) => ({
      title: TITLES[at % TITLES.length] || 'x'.repeat(4096),
      reason: (['legacy_id', 'episode', 'malformed'] as const)[at % 3],
    })),
  }),
  library_export: () => ({
    file: `/home/user/${'a-folder-with-a-very-long-name/'.repeat(6)}library.json`,
    shows: 123_456,
    history: 1_234_567,
  }),
};

const nothing = () => ({ shows: [], fetched_at: Math.floor(Date.now() / 1000), stale: false });

const empty: Answers = {
  library_list: (): LibraryList => ({
    counts: { watching: 0, planning: 0, completed: 0, paused: 0, dropped: 0 },
    entries: [],
  }),
  history_list: (): HistoryPage => ({ items: [], next: null }),
  catalog_search_metadata: () => [],
  ...home(
    () => ({ season: nothing(), trending: nothing() }),
    (): HomeLocal => ({ continue_watching: [], planned: [] }),
  ),
};

const unreached = (service: 'anilist', code: string) => () => {
  queueMicrotask(() => void emit('moonreel://app/connection', { service, online: false }));
  return Promise.reject(error(code, undefined, true));
};

const offline: Answers = {
  catalog_search_metadata: unreached('anilist', 'catalog.network'),
  catalog_check_connection: unreached('anilist', 'catalog.network'),
  ...home(unreached('anilist', 'catalog.network')),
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
  ...home((refresh) => {
    if (refresh) return Promise.reject(error('catalog.network', undefined, true));
    const { season, trending } = listingsFixture();
    return { season: { ...season, stale: true }, trending: { ...trending, stale: true } };
  }),
};

const notice = (level: MessageLevel): ProjectMessage => ({
  id: `made-up-${level}`,
  level,
  text: {
    en:
      level === 'warning'
        ? 'AniList is currently unreachable. Wait a moment and retry.'
        : 'The next version of Moonreel needs a newer system.',
  },
  until: null,
});

const appScenarios = {
  notice: { app: { messages: [notice('info')] } },
  'notice-warning': { app: { messages: [notice('warning')] } },
} satisfies Record<string, Scenario>;

/** What is known of a newer Moonreel. */
const updateScenarios = {
  update: { update: { known: { offer: appOfferFixture } } },
  /** A copy that cannot put it in its own place. */
  'update-announce': { update: { known: { offer: { ...appOfferFixture, can_install: false } } } },
  /** With nothing that says what is new. */
  'update-bare': { update: { known: { offer: { ...appOfferFixture, changes: undefined } } } },
  'update-busy': { update: { known: { offer: appOfferFixture }, busy: { downloads: 2, playing: 1 } } },
  'update-loading': {
    update: {
      known: {
        offer: appOfferFixture,
        state: { kind: 'downloading', received: 64_000_000, total: 162_000_000 },
      },
    },
  },
  /** Something began while it was fetched. */
  'update-installed': {
    update: {
      known: { offer: appOfferFixture, state: { kind: 'installed' } },
      busy: { downloads: 1, playing: 0 },
    },
  },
  'update-restarting': { update: { known: { offer: appOfferFixture, state: { kind: 'restarting' } } } },
  'update-failed': {
    update: {
      known: {
        offer: appOfferFixture,
        state: { kind: 'failed', error: error('updates.app_install_failed', { reason: 'signature' }) },
      },
    },
  },
  'update-never': { update: { known: { checked_at: undefined, answered: false } } },
  // After a start, before the first check of this run.
  'update-not-yet': { update: { known: { answered: false } } },
  'update-check-fails': { update: { check: fails(error('updates.app_check_failed', undefined, true)) } },
  /** A build without a key. */
  'update-off': { update: { known: { state: { kind: 'off' }, checked_at: undefined, answered: false } } },
} satisfies Record<string, Scenario>;

export const scenarios = {
  ...appScenarios,
  ...updateScenarios,
  worst: { answers: worst },
  empty: { answers: empty },
  /** Someone who has not watched anything yet. */
  'nothing-started': { answers: home(listingsFixture, (): HomeLocal => ({ continue_watching: [], planned: [] })) },
  stale: { answers: stale },
  'identify-fails': { answers: { catalog_identify: fails(error('catalog.not_identified')) } },
  offline: { answers: offline },
  slow: {
    answers: {
      catalog_home: never,
      catalog_search_metadata: never,
      catalog_rematch: never,
      library_list: never,
      history_list: never,
    },
  },
  'lists-fail': {
    answers: {
      library_list: fails(error('storage.io', undefined, true)),
      history_list: fails(error('storage.io', undefined, true)),
    },
  },
  'listings-fail': { answers: home(fails(error('catalog.network', undefined, true))) },
  'home-fails': { answers: home(listingsFixture, fails(error('storage.io', undefined, true))) },
  'rematch-fails': { answers: { catalog_rematch: fails(error('storage.io', undefined, true)) } },
  'dub-missing': { player: { noDub: true } },
  countdown: { player: { nearEnd: true } },
  'file-missing': { player: { fails: error('player.file_missing') } },
  'file-broken': { player: { fails: error('player.file_failed') } },
  'stream-error': { player: { fails: error('player.stream_failed', undefined, true) } },
  'no-player': {
    answers: {
      player_list_backends: () =>
        backendsFixture.map((one) => ({
          ...one,
          available: false,
          path: null,
          version: null,
          reason: 'not_installed',
          control: false,
          used: false,
        })),
    },
    player: {
      fails: error('player.no_backend', {
        reason: 'not_installed',
        command: 'sudo apt install mpv yt-dlp ffmpeg',
        family: 'debian',
      }),
    },
  },
  'no-pictures': { pictures: false },
  /** An installation that has not been through the first run. */
  'setup-new': { setup: { record: { completed: false, notice_accepted: false, anicli_import_offered: false } } },
  'history-missing': {
    answers: {
      history_import_anicli: () => ({
        ...anicliFixture,
        found: false,
        shows: 0,
        added: 0,
        updated: 0,
        unchanged: 0,
        episodes: 0,
        skipped: [],
      }),
    },
  },
  'history-known': {
    answers: {
      history_import_anicli: () => ({ ...anicliFixture, added: 0, updated: 0, unchanged: 14, episodes: 0 }),
    },
  },
  'history-unreadable': {
    answers: {
      history_import_anicli: fails(error('library.anicli_unreadable', { path: anicliFixture.file }, true)),
    },
  },
  'transfer-fails': {
    answers: {
      history_import_anicli: ({ preview }) =>
        preview ? anicliFixture : Promise.reject(error('storage.io', undefined, true)),
      library_export: fails(error('library.export_failed', { path: '/media/user/stick/library.json' })),
      library_import: fails(error('library.import_newer')),
    },
  },
  'no-licences': { answers: { app_licences: () => ({ ...licencesFixture, packages: [], texts: [] }) } },
  'licences-fail': { answers: { app_licences: fails(error('app.internal')) } },
  'export-fails': {
    answers: {
      app_export_diagnostics: fails(error('app.export_failed', { path: '/media/user/stick/report.zip' })),
    },
  },
  'reset-fails': {
    answers: {
      app_reset: fails(error('storage.io')),
      settings_reset: fails(error('storage.io')),
      app_restore_backup: fails(error('storage.io', undefined, true)),
      app_start_fresh: fails(error('storage.io', undefined, true)),
    },
  },
  /** The app stays, and nothing looks for a newer version of it. */
  'database-unreadable': { storage: { storage_error: error('storage.io'), app_update: null } },
  'database-damaged': { storage: { storage_error: error('storage.corrupt'), backup_date: 1_790_000_000 } },
  'database-damaged-no-backup': { storage: { storage_error: error('storage.corrupt') } },
  'database-not-updated': {
    storage: { storage_error: error('storage.migration_failed', { backup: 'moonreel.db.bak-9' }) },
  },
  'settings-folder-refused': { answers: { settings_choose_path: fails(error('app.setting_invalid')) } },
  'tools-missing': { setup: { system: withoutTools } },
  'tools-old': {
    setup: {
      system: {
        ...systemCopiesFixture,
        mpv: { version: '0.34.1', path: '/usr/bin/mpv', too_old: true },
        ffmpeg: { version: '4.4.2', path: '/usr/bin/ffmpeg', too_old: true },
      },
      own: { yt_dlp: '2026.9.1' },
    },
  },
  'tools-offline': {
    setup: {
      system: withoutTools,
      list: { state: 'unavailable', error: error('updates.manifest_unreachable', undefined, true) },
      offline: error('updates.manifest_unreachable', undefined, true),
    },
  },
  /** A build without keys, which trusts no list. */
  'tools-nolist': { setup: { system: withoutTools, list: { state: 'untrusted' } } },
  'tools-installing': {
    setup: {
      system: withoutTools,
      installing: [
        { tool: 'yt_dlp', phase: 'downloading', received: 18_000_000, total: 41_508_826, error: null },
        { tool: 'ffmpeg', phase: 'unpacking', received: 54_834_744, total: 54_834_744, error: null },
      ],
    },
  },
  'tools-failed': {
    setup: { system: withoutTools, ends: error('setup.checksum_mismatch', { tool: 'yt-dlp' }, true) },
  },
  quality: {
    answers: { settings_get_all: () => ({ ...settingsFixture, 'playback.quality': '1080' }) },
    player: { qualityFallback: true },
  },
} satisfies Record<string, Scenario>;

export type ScenarioName = keyof typeof scenarios;

/** The parts of the named scenarios, those of a later one over those of an earlier one. */
export function scenario(names: readonly string[]): {
  answers: Answers;
  player: PlayerScene;
  pictures: boolean;
  app: AppScene;
  setup: SetupScene;
  storage: StorageScene;
  update: AppUpdateScene;
} {
  const chosen = names.map((name) => (scenarios as Record<string, Scenario>)[name] ?? {});
  return {
    answers: Object.assign({}, ...chosen.map((one) => one.answers)) as Answers,
    player: Object.assign({}, ...chosen.map((one) => one.player)) as PlayerScene,
    pictures: chosen.every((one) => one.pictures !== false),
    app: Object.assign({}, ...chosen.map((one) => one.app)) as AppScene,
    setup: Object.assign({}, ...chosen.map((one) => one.setup)) as SetupScene,
    storage: Object.assign({}, ...chosen.map((one) => one.storage)) as StorageScene,
    update: Object.assign({}, ...chosen.map((one) => one.update)) as AppUpdateScene,
  };
}
