// SPDX-License-Identifier: GPL-3.0-or-later
// The states the screens have to show, chosen by `?mock=` in `npm run dev:mock` and by name
// in the screen tests (docs/19, Running the interface without the host).
import { emit } from '@tauri-apps/api/event';
import type { Bootstrap } from '../bindings/Bootstrap';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { CloseRequest } from '../bindings/CloseRequest';
import type { CommandError } from '../bindings/CommandError';
import type { DownloadItem } from '../bindings/DownloadItem';
import type { DownloadJob } from '../bindings/DownloadJob';
import type { EnginePack } from '../bindings/EnginePack';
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
import type { UntestedResult } from '../bindings/UntestedResult';
import type { Verdict } from '../bindings/Verdict';
import type { WantedShow } from '../bindings/WantedShow';
import type { Answers } from '.';
import {
  catalogFixture,
  continueFixture,
  homeShowFixture,
  listingsFixture,
  matchFixture,
  showInfoFixture,
  unmatchedFixture,
} from './catalog';
import { downloadedFileFixture, downloadFixture, downloadsFixture, downloadsMock } from './downloads';
import {
  enginePacksFixture,
  episodesFixture,
  newerPackFixture,
  searchFixture,
  untestedPackFixture,
  type EngineScene,
} from './engine';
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
  engine?: EngineScene;
  setup?: SetupScene;
  storage?: StorageScene;
  update?: AppUpdateScene;
}

/** What the start says about data that cannot be used. */
export type StorageScene = Partial<Pick<Bootstrap, 'storage_error' | 'backup_date' | 'app_update'>>;

/** The machine has what the engine needs and nothing else. */
const { sh, sed, grep, curl } = systemCopiesFixture;
const withoutTools: SetupScene['system'] = { sh, sed, grep, curl };

const error = (code: string, params?: CommandError['params'], retryable = false): CommandError => ({
  code,
  params,
  retryable,
});

const fails = (answer: CommandError) => () => Promise.reject(answer);
const never = () => new Promise(() => {});

/** The window is asked to close, a moment after the page is up. */
const closes = (request: CloseRequest): Answers => ({
  app_set_host_strings: () => {
    setTimeout(() => void emit('moonreel://app/close-requested', request), 500);
    return null;
  },
});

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

const failed = (id: number, code: string, params?: CommandError['params'], more: Partial<DownloadJob> = {}) =>
  downloadFixture(id, { state: 'failed', error: error(code, params), ...more });

/** One job for each way a download fails, and one whose subtitles went wrong. */
const failedJobs = () => [
  failed(1, 'engine.no_sources', { mode: 'dub' }, { mode: 'dub' }),
  failed(2, 'downloads.output_invalid'),
  failed(3, 'downloads.output_invalid', { found_s: 12 * 60, expected_s: 24 * 60 }, { received_bytes: 1 }),
  failed(4, 'downloads.file_exists', { path: '/home/user/Videos/Moonreel/Episode 4.mp4' }),
  failed(5, 'downloads.permission_denied', { path: '/media/stick' }),
  failed(6, 'downloads.tool_missing', { tool: 'ffmpeg' }),
  failed(7, 'downloads.tool_failed', { tool: 'yt-dlp', exit_code: '1' }),
  failed(8, 'engine.something_new'),
  downloadFixture(9, { state: 'completed', subtitle_warning: 'fetch_failed' }),
  downloadFixture(10, {
    state: 'queued',
    retry_at: Math.floor(Date.now() / 1000) + 2 * 60,
    error: error('downloads.stalled'),
  }),
];

const missingTool = error('downloads.tool_missing', {
  tool: 'ffmpeg',
  command: 'sudo pacman -S yt-dlp ffmpeg',
  family: 'arch',
});

/** Titles and figures as large as they come. */
const crowdedJobs = () =>
  TITLES.map((title, at) =>
    downloadFixture(at + 1, {
      ...downloadsFixture[at % downloadsFixture.length],
      id: at + 1,
      title,
      episode: at % 2 ? '1089.5' : '100000',
      total_bytes: 987_654_321_000,
      speed_bps: 987_654_321,
      eta_seconds: 359_999,
    }),
  );

const crowdedFiles = () =>
  TITLES.flatMap((title, at) =>
    [1, 2].map((of) =>
      downloadedFileFixture(at * 2 + of, {
        anilist_id: at + 1,
        title,
        episode: of === 1 ? '1089.5' : '100000',
        size_bytes: 987_654_321_000,
        ...(of === 2 && { incomplete: { found_s: 359_999, expected_s: 360_000 } }),
      }),
    ),
  );

/** A drive whose files the trash cannot take, as on the systems that have none yet. */
function noTrash(): Answers {
  const host = downloadsMock();
  return {
    ...host,
    downloads_delete_file: (args) =>
      args.permanently ? host.downloads_delete_file(args) : Promise.reject(error('downloads.trash_unavailable')),
  };
}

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
  ...downloadsMock(crowdedJobs(), { files: crowdedFiles() }),
  ...longHome,
  ...longLists,
  catalog_search_metadata: () => TITLES.map((title, at) => titled(at + 1, title)),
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

/** Results that the source named without an ID: one is guessed, one is of a kind not shown. */
const guessed: Answers = {
  engine_search: () => [...searchFixture, ...unmatchedFixture],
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

const nothing = () => ({ shows: [], fetched_at: Math.floor(Date.now() / 1000), stale: false });

const empty: Answers = {
  ...downloadsMock([], { files: [] }),
  library_list: (): LibraryList => ({
    counts: { watching: 0, planning: 0, completed: 0, paused: 0, dropped: 0 },
    entries: [],
  }),
  history_list: (): HistoryPage => ({ items: [], next: null }),
  engine_search: () => [],
  catalog_search_metadata: () => [],
  ...home(
    () => ({ season: nothing(), trending: nothing() }),
    (): HomeLocal => ({ continue_watching: [], planned: [] }),
  ),
};

/**
 * As the host does after a request that did not get there. The report waits for the page's
 * effects, one of which starts to listen.
 */
const unreached = (service: 'source' | 'anilist', code: string) => () => {
  queueMicrotask(() => void emit('moonreel://app/connection', { service, online: false }));
  return Promise.reject(error(code, undefined, true));
};

const offline: Answers = {
  engine_search: unreached('source', 'engine.network'),
  engine_episodes: unreached('source', 'engine.network'),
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

const newer = newerPackFixture;
const installedPacks = enginePacksFixture.packs;
const withPack = (pack: EnginePack) => ({ packs: { packs: [pack, ...installedPacks] } });
const untestedInUse: EngineScene = {
  status: {
    pack: untestedPackFixture.id,
    ani_cli_version: untestedPackFixture.ani_cli_version,
    origin: 'untested',
    mode: 'fallback',
    limited_by: 'no_bridge',
  },
  packs: {
    packs: [
      { ...untestedPackFixture, active: true, test: 'passed', tested_at: 1_766_780_000 },
      ...installedPacks.map((pack) => ({ ...pack, active: false })),
    ],
  },
};
const notice = (level: MessageLevel): ProjectMessage => ({
  id: `made-up-${level}`,
  level,
  text: {
    en:
      level === 'warning'
        ? 'The source is down for everyone. Wait for it: a new installation does not help.'
        : 'The next version of Moonreel needs a newer system.',
  },
  until: null,
});
const didNot = (verdict: Verdict, operation: string, code: string): UntestedResult => ({
  verdict,
  stopped: { operation, error: error(code) },
});

const engineScenes = {
  limited: { status: { mode: 'fallback', limited_by: 'mismatch' } },
  'engine-forced': { status: { mode: 'fallback', limited_by: 'forced' } },
  'engine-none': {
    status: {
      pack: null,
      ani_cli_version: null,
      origin: null,
      mode: null,
      last_use: null,
      problem: error('engine.pack_invalid'),
    },
    packs: { works: true, packs: installedPacks.map((pack) => ({ ...pack, active: false })) },
  },
  'engine-broken': {
    status: { last_use: { at: 1_766_780_000, code: 'engine.parse_failed' } },
    packs: {
      works: false,
      packs: installedPacks.map((pack) => (pack.active ? { ...pack, test: 'failed', tested_at: 1_766_780_000 } : pack)),
    },
    test: {
      mode: 'bridge',
      steps: [
        { operation: 'search', duration_ms: 420 },
        { operation: 'episodes', duration_ms: 1310, error: error('engine.parse_failed') },
      ],
    },
  },
  'engine-testing': { packs: { testing: ['0.0.0-fixture-1'] } },
  /** A check that the protection of the source turned away. */
  'engine-blocked': {
    test: {
      mode: 'bridge',
      steps: [{ operation: 'search', duration_ms: 910, error: error('engine.cloudflare_blocked') }],
    },
  },
  'engine-one-failure': { status: { last_use: { at: 1_766_780_000, code: 'engine.no_valid_sources' } } },
  'engine-unused': { status: { last_use: null }, packs: { checked_at: null, checked_recently: false } },
  'engine-no-keys': {
    packs: { can_check: false, checked_at: null, checked_recently: false, list_date: null, packs: [installedPacks[0]] },
  },
  'engine-no-keys-pinned': {
    packs: {
      can_check: false,
      checked_at: null,
      checked_recently: false,
      list_date: null,
      packs: [{ ...installedPacks[0], pinned: true }],
    },
  },
  'engine-withdrawn': {
    status: {
      pack: null,
      ani_cli_version: null,
      origin: null,
      mode: null,
      last_use: null,
      problem: error('engine.pack_revoked'),
    },
    packs: { packs: [{ ...installedPacks[0], active: false, state: 'revoked' }] },
  },
  'engine-install-fails': { check: error('updates.pack_install_failed', undefined, true) },
  'engine-check-fails': {
    packs: { checked_recently: false, check_error: error('updates.manifest_unreachable', undefined, true) },
    check: error('updates.manifest_unreachable', undefined, true),
  },
  'engine-update': {
    packs: { packs: [newer, ...installedPacks], available: { pack: newer.id, version: newer.ani_cli_version } },
    check: newer,
  },
  'engine-finds': { check: newer },
  'engine-waiting': withPack({ ...newer, installed: true }),
  'engine-new-failed': withPack({ ...newer, installed: true, test: 'failed', tested_at: 1_766_795_000 }),
  'engine-pinned': {
    packs: {
      packs: [newer, ...installedPacks.map((pack) => (pack.active ? { ...pack, pinned: true } : pack))],
    },
    check: newer,
  },
  'engine-needs-app': { packs: { needs_app: { pack: '9.0.0-fixture-1', version: '9.0.0' } } },
  'engine-revoked': {
    packs: {
      packs: installedPacks.map((pack) => (pack.active ? pack : { ...pack, state: 'revoked' as const, test: null })),
    },
  },
  'engine-untested': untestedInUse,
  'engine-untested-testing': {
    packs: { packs: [untestedPackFixture, ...installedPacks], testing: [untestedPackFixture.id] },
    found: {
      kind: 'installed',
      pack: untestedPackFixture.id,
      version: untestedPackFixture.ani_cli_version,
      sha256: 'b',
      is_checked: false,
      active: false,
    },
  },
  'engine-untested-failed': withPack({
    ...untestedPackFixture,
    test: 'failed',
    tested_at: Math.floor(Date.now() / 1000) - 3600,
  }),
  'engine-untested-unclear': withPack({ ...untestedPackFixture, test: 'unclear', tested_at: 1_766_795_000 }),
  'engine-slow': { slow: ['test', 'check', 'fetch', 'accept'] },
  'accept-slow': { slow: ['accept'] },
  'untested-fails': { tried: didNot('failed', 'episodes', 'engine.parse_failed') },
  'untested-unclear': { tried: didNot('unclear', 'search', 'engine.network') },
  'untested-expired': { tried: error('updates.untested_expired') },
  'untested-offline': { found: error('updates.untested_fetch_failed', undefined, true) },
  'untested-rejected': { found: error('updates.untested_rejected') },
  'untested-revoked': { found: error('updates.untested_withdrawn') },
  'untested-same': {
    found: {
      kind: 'installed',
      pack: '0.0.0-fixture-1',
      version: '0.0.0',
      sha256: 'a',
      is_checked: true,
      active: true,
    },
  },
  'untested-listed': {
    packs: { packs: [newer, ...installedPacks] },
    found: { kind: 'listed', pack: newer.id, version: newer.ani_cli_version },
  },
  banner: { due: true, packs: { works: false, checked_recently: false } },
  'banner-nothing': { due: true, packs: { works: false } },
  notice: { messages: [notice('info')] },
  'notice-warning': { messages: [notice('warning')] },
} satisfies Record<string, EngineScene>;

/** Each scene of the engine as a scenario of its own. */
const engineScenarios = Object.fromEntries(
  Object.entries(engineScenes).map(([name, engine]) => [name, { engine }]),
) as Record<keyof typeof engineScenes, { engine: EngineScene }>;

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
  ...engineScenarios,
  ...updateScenarios,
  worst: { answers: worst },
  modes: {
    engine: { status: { mode_scope: 'all' } },
    answers: {
      engine_episodes: ({ mode }) =>
        mode === 'dub' ? Promise.reject(error('engine.no_episodes')) : Promise.resolve(['1', '2']),
    },
  },
  empty: { answers: empty },
  /** Someone who has not watched anything yet. */
  'nothing-started': { answers: home(listingsFixture, (): HomeLocal => ({ continue_watching: [], planned: [] })) },
  guessed: { answers: guessed },
  stale: { answers: stale },
  'identify-fails': { answers: { catalog_identify: fails(error('catalog.not_identified')) } },
  offline: { answers: offline },
  slow: {
    answers: {
      engine_search: never,
      engine_episodes: never,
      catalog_home: never,
      catalog_search_metadata: never,
      catalog_rematch: never,
      library_list: never,
      history_list: never,
      downloads_list: never,
      downloads_files: never,
    },
  },
  'lists-fail': {
    answers: {
      library_list: fails(error('storage.io', undefined, true)),
      history_list: fails(error('storage.io', undefined, true)),
      downloads_list: fails(error('storage.io', undefined, true)),
      downloads_files: fails(error('storage.io', undefined, true)),
    },
  },
  'listings-fail': { answers: home(fails(error('catalog.network', undefined, true))) },
  'home-fails': { answers: home(listingsFixture, fails(error('storage.io', undefined, true))) },
  'rematch-fails': { answers: { catalog_rematch: fails(error('storage.io', undefined, true)) } },
  unavailable: { answers: { engine_episodes: fails(error('engine.result_shifted')) } },
  unreleased: { answers: { engine_episodes: fails(error('engine.no_episodes')) } },
  long: { answers: { engine_episodes: () => Array.from({ length: 1100 }, (_, at) => String(at + 1)) } },
  'dub-missing': { player: { noDub: true } },
  countdown: { player: { nearEnd: true } },
  // Only the dub of the first episode is here, and the source cannot be reached.
  'offline-sub': {
    answers: downloadsMock([], { files: [downloadedFileFixture(1, { mode: 'dub' })] }),
    player: { fails: error('engine.network', undefined, true) },
  },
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
  'queue-paused': { answers: downloadsMock(downloadsFixture, { paused: true }) },
  'queue-disk-full': {
    answers: downloadsMock(downloadsFixture, {
      paused_by: error('downloads.disk_full', { free: 1_400_000_000, needed: 3_200_000_000 }),
    }),
  },
  'queue-failures': {
    answers: downloadsMock(downloadsFixture, { paused_by: error('engine.parse', undefined, true) }),
  },
  'queue-errors': { answers: downloadsMock(failedJobs(), { missing: missingTool }) },
  'no-tools': {
    answers: downloadsMock([failed(1, 'downloads.tool_missing', { tool: 'ffmpeg' })], { missing: missingTool }),
  },
  'downloads-live': { answers: downloadsMock(downloadsFixture, { live: true }) },
  'library-no-trash': { answers: noTrash() },
  'library-delete-fails': {
    answers: {
      downloads_delete_file: fails(error('storage.io', undefined, true)),
      downloads_reveal_file: fails(error('downloads.file_missing')),
    },
  },
  'library-rescan-slow': { answers: { downloads_rescan: never } },
  'settings-folder-refused': { answers: { settings_choose_path: fails(error('app.setting_invalid')) } },
  'download-fresh': { answers: downloadsMock([], { files: [] }) },
  'download-nothing': {
    answers: downloadsMock([], {
      files: episodesFixture.map((episode, at) => downloadedFileFixture(at + 1, { episode })),
    }),
  },
  'download-space': {
    answers: {
      ...downloadsMock([], { files: [] }),
      downloads_estimate: ({ items }) => {
        const count = (items as unknown[]).length;
        return { needed_bytes: count * 600_000_000, free_bytes: 400_000_000, fits: count === 0, tools_missing: null };
      },
    },
  },
  'download-estimate-slow': { answers: { ...downloadsMock([], { files: [] }), downloads_estimate: never } },
  'download-estimate-fails': {
    answers: {
      ...downloadsMock([], { files: [] }),
      downloads_estimate: fails(error('storage.io', undefined, true)),
    },
  },
  'download-adding-slow': { answers: { ...downloadsMock([], { files: [] }), downloads_enqueue: never } },
  'download-fails': {
    answers: { ...downloadsMock([], { files: [] }), downloads_enqueue: fails(error('storage.io', undefined, true)) },
  },
  'download-some-refused': {
    answers: {
      ...downloadsMock([], { files: [] }),
      downloads_enqueue: ({ items }) => {
        const [first, ...rest] = items as DownloadItem[];
        return {
          added: [downloadFixture(1, { episode: first.episode, mode: first.mode })],
          refused: rest.map(({ anilist_id, episode, mode }) => ({
            anilist_id,
            episode,
            mode,
            error: error('downloads.duplicate'),
          })),
        };
      },
    },
  },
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
  'close-question': { answers: closes({ kind: 'ask', with_player: false, has_tray: true }) },
  'close-question-player': { answers: closes({ kind: 'ask', with_player: true, has_tray: true }) },
  'close-no-tray': { answers: closes({ kind: 'no_tray' }) },
  quality: {
    answers: { settings_get_all: () => ({ ...settingsFixture, 'playback.quality': '1080' }) },
    player: { qualityFallback: true },
  },
} satisfies Record<string, Scenario>;

export type ScenarioName = keyof typeof scenarios;

/** One engine that is in all of these states. */
const mergedScenes = (scenes: EngineScene[]): EngineScene => ({
  ...(Object.assign({}, ...scenes) as EngineScene),
  status: Object.assign({}, ...scenes.map((scene) => scene.status)) as EngineScene['status'],
  packs: Object.assign({}, ...scenes.map((scene) => scene.packs)) as EngineScene['packs'],
});

/** The parts of the named scenarios, those of a later one over those of an earlier one. */
export function scenario(names: readonly string[]): {
  answers: Answers;
  player: PlayerScene;
  pictures: boolean;
  engine: EngineScene;
  setup: SetupScene;
  storage: StorageScene;
  update: AppUpdateScene;
} {
  const chosen = names.map((name) => (scenarios as Record<string, Scenario>)[name] ?? {});
  return {
    answers: Object.assign({}, ...chosen.map((one) => one.answers)) as Answers,
    player: Object.assign({}, ...chosen.map((one) => one.player)) as PlayerScene,
    pictures: chosen.every((one) => one.pictures !== false),
    engine: mergedScenes(chosen.map((one) => one.engine ?? {})),
    setup: Object.assign({}, ...chosen.map((one) => one.setup)) as SetupScene,
    storage: Object.assign({}, ...chosen.map((one) => one.storage)) as StorageScene,
    update: Object.assign({}, ...chosen.map((one) => one.update)) as AppUpdateScene,
  };
}
