// SPDX-License-Identifier: GPL-3.0-or-later
// The states the screens have to show, chosen by `?mock=` in `npm run dev:mock` and by name
// in the screen tests (docs/19, Running the interface without the host).
import { emit } from '@tauri-apps/api/event';
import type { Bootstrap } from '../bindings/Bootstrap';
import type { CatalogRow } from '../bindings/CatalogRow';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { CatalogTaste } from '../bindings/CatalogTaste';
import type { CharacterPage } from '../bindings/CharacterPage';
import type { CommandError } from '../bindings/CommandError';
import type { HistoryItem } from '../bindings/HistoryItem';
import type { HistoryPage } from '../bindings/HistoryPage';
import type { DiscoverQuery } from '../bindings/DiscoverQuery';
import type { LibraryFilter } from '../bindings/LibraryFilter';
import type { LibraryList } from '../bindings/LibraryList';
import type { LibraryStatus } from '../bindings/LibraryStatus';
import type { LibraryRoot } from '../bindings/LibraryRoot';
import type { LocalGroup } from '../bindings/LocalGroup';
import type { LocalShow } from '../bindings/LocalShow';
import type { CatalogSchedule } from '../bindings/CatalogSchedule';
import type { LocalShowSummary } from '../bindings/LocalShowSummary';
import type { LocalAvailability } from '../bindings/LocalAvailability';
import type { NotificationItem } from '../bindings/NotificationItem';
import type { Person } from '../bindings/Person';
import type { RowId } from '../bindings/RowId';
import type { SearchResults } from '../bindings/SearchResults';
import type { ShowCard } from '../bindings/ShowCard';
import type { ShowInfo } from '../bindings/ShowInfo';
import type { StaffPage } from '../bindings/StaffPage';
import type { StatsOverview } from '../bindings/StatsOverview';
import type { StudioPage } from '../bindings/StudioPage';
import type { WantedShow } from '../bindings/WantedShow';
import type { Answers } from '.';
import { catalogFixture, homeShowFixture, showInfoFixture } from './catalog';
import { libraryEntry, noCounts } from './library';
import { largeSeason, largeShows, largeTrending, type LargeShow } from './large';
import type { PlayerScene } from './player';
import { backendsFixture } from './player';
import { cardOf, discoverFixture, filtersFixture, foundFixture, ownFixture, rowFixture } from './rows';
import { licencesFixture } from './settings';
import { systemCopiesFixture, type SetupScene } from './setup';
import { statsFixture } from './stats';
import { accountFixture, queueFixture, trackersMock } from './trackers';
import { appOfferFixture, type AppUpdateScene } from './updates';

interface Scenario {
  answers?: Answers;
  player?: PlayerScene;
  pictures?: false;
  setup?: SetupScene;
  storage?: StorageScene;
  update?: AppUpdateScene;
}

/** What the start says about data that cannot be used. */
export type StorageScene = Partial<
  Pick<Bootstrap, 'storage_error' | 'backup_date' | 'app_update' | 'unread_notifications' | 'accounts'>
>;

const withoutTools: SetupScene['system'] = {};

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
      studios: TITLES.slice(0, 5).map((name, at) => ({ id: at + 1, name })),
      producers: TITLES.slice(0, 5).map((name, at) => ({ id: at % 2 ? null : at + 1, name })),
      source: 'MULTIMEDIA_PROJECT',
      popularity: 12_345_678,
      favourites: 12_345_678,
      hashtag: `#${TITLES[1]} #second`,
      trailer: { id: 'x', site: 'dailymotion' },
      tags: Array.from({ length: 60 }, (_, at) => ({
        name: at % 9 === 0 ? `${TITLES[at % 2]} ${at}` : `Tag ${at}`,
        rank: at % 5 === 0 ? null : 100 - at,
        is_spoiler: at % 4 === 1,
      })),
      characters: Array.from({ length: 25 }, (_, at) => ({
        id: at % 5 === 4 ? null : at + 1,
        name: TITLES[at % 6]!,
        role: at === 0 ? 'NARRATOR' : 'SUPPORTING',
        image_url: null,
        va_id: at + 1,
        va_name: at % 3 ? TITLES[(at + 1) % 6]! : null,
        va_lang: 'Japanese',
        va_image_url: null,
      })),
      staff: Array.from({ length: 25 }, (_, at) => ({
        id: at + 1,
        name: TITLES[at % 6]!,
        role: at % 4 ? 'Key Animation (eps 1-100, 204, 333, 1089.5), Second Key Animation (OP2, ED14)' : null,
        image_url: null,
      })),
      recommendations: longCards().map(({ show }, at) => ({
        anilist_id: at + 21,
        title_romaji: show.title,
        title_english: show.title,
        format: at % 2 ? null : 'TV_SHORT',
        episodes_total: 100_000,
        score: 100,
        cover_color: null,
        cover_url: null,
        rating: 100_000,
      })),
      episode_titles: TITLES.map((name, at) => ({ episode: String(at + 1), title: name })),
      rankings: ['RATED', 'POPULAR'].flatMap((kind) => [
        { rank: 100, kind, format: 'TV_SHORT', year: null, season: null, all_time: true },
        { rank: 100, kind, format: 'TV_SHORT', year: 2026, season: null, all_time: false },
        { rank: 100, kind, format: 'TV_SHORT', year: 2026, season: 'SUMMER', all_time: false },
      ]),
      score_distribution: [10, 20, 30, 40, 50, 60, 70, 80, 90, 100].map((score) => ({
        score,
        amount: score === 100 ? 12_345_678 : score === 10 ? 0 : 1,
      })),
      status_distribution: ['CURRENT', 'PLANNING', 'COMPLETED', 'DROPPED', 'PAUSED', 'NEW_WORD'].map((status) => ({
        status,
        amount: 12_345_678,
      })),
      external_links: Array.from({ length: 24 }, (_, at) => ({
        site: at % 6 ? `Site ${at}` : TITLES[1]!,
        url: `https://example.org/${at}`,
        kind: 'INFO',
        language: at % 2 ? 'Portuguese (Brazil)' : null,
      })),
      reviews: TITLES.slice(0, 5).map((author, at) => ({
        id: at + 1,
        summary: at % 2 ? TITLES[1]! : 'The keeper counts the ships. '.repeat(10),
        score: 100,
        rating: 1_234_567,
        votes: 12_345_678,
        author,
      })),
      relations: TITLES.map((related, at) => ({
        anilist_id: at + 11,
        relation: at === 0 ? 'ADAPTATION' : 'SIDE_STORY',
        title_english: related,
        title_romaji: null,
        format: null,
        cover_url: null,
        cover_color: null,
      })),
    },
  };
}

const now = () => Math.floor(Date.now() / 1000);

/** The rows of what is on this computer, for which AniList is not asked. */
const OWN: readonly RowId[] = ['continue', 'up_next', 'new_on_disk', 'ready_to_start', 'rewatch'];
const isOwn = (id: RowId) => OWN.includes(id) || id.startsWith('collection:');

const rowOf = (id: RowId, shows: ShowCard[]): CatalogRow => ({
  id,
  shows,
  fetched_at: isOwn(id) ? null : now(),
  stale: false,
});

/**
 * The rows of Home. What is on this computer then no longer changes. `ask` answers for AniList,
 * where asking it anew does not simply go well.
 */
const home = (row: (id: RowId) => CatalogRow = rowFixture, ask?: () => unknown): Answers => ({
  catalog_rows: ({ ids, refresh }) => (refresh && ask ? ask() : (ids as RowId[]).map(row)),
});

/** AniList is away, and nothing of it was kept. */
const unknown = (id: RowId): CatalogRow =>
  isOwn(id) ? rowFixture(id) : { id, shows: [], fetched_at: null, stale: true };

const noTaste = (): CatalogTaste => ({ because: [], genres: [], collections: [], trackers: [] });

/** The list a filter names. The shows of these scenarios are in no collection. */
const statusIn = (filter: unknown) => {
  const wanted = filter as LibraryFilter;
  return 'status' in wanted ? wanted.status : 'watching';
};

const titled = (anilist: number, title: string): ShowInfo => ({
  ...showInfoFixture(anilist, title),
  title_english: title,
  title_romaji: title,
});

/** Airs in three years. */
const airingFor = (anilist: number, title: string) => ({
  ...titled(anilist, title),
  status: 'RELEASING',
  next_airing_episode: 100_001,
  next_airing_at: now() + 3 * 365 * 24 * 60 * 60,
});

const diskOf = (episodes: number): LocalAvailability => ({
  episode_count: episodes,
  movie_count: 0,
  extra_count: 0,
  has_files: true,
  last_added_at: now(),
  total_bytes: 850_000_000 * episodes,
  missing_count: 0,
});

const longCards = () =>
  TITLES.map((title, at): ShowCard => {
    const info = {
      ...airingFor(at + 1, title),
      episodes_total: 100_000,
      duration_min: 1234,
      genres: ['Psychological', 'Slice of Life', 'Supernatural', 'Mahou Shoujo'],
      synopsis: `${'The keeper counts the ships and writes each of them down. '.repeat(30)}\n\n${TITLES[1]}`,
      banner: at % 2 === 0,
    };
    return {
      show: { anilist_id: at + 1, title, info },
      availability: diskOf(100_000),
      status: 'planning',
      next: {
        episode: at % 2 ? '1089.5' : '100000',
        file_id: at % 3 === 2 ? null : at + 1,
        position: at % 2 ? 0 : 4324,
        duration: at % 2 ? null : 86_200,
        mode: 'sub',
        new: at % 2 === 1,
      },
      airing: { episode: 100_001, at: info.next_airing_at },
    };
  });

const longPerson = (id: number): Person => ({
  id,
  name: TITLES[0]!,
  native_name: TITLES[2]!,
  image_url: null,
  description: `${'Born by the sea, and never far from it since. '.repeat(40)}\n\n${TITLES[1]}`,
});

const longHome: Answers = {
  ...home((id) => rowOf(id, longCards())),
  catalog_taste: (): CatalogTaste => ({
    because: TITLES.slice(0, 2).map((title, at) => ({ anilist_id: at + 1, title, info: titled(at + 1, title) })),
    genres: ['Psychological', TITLES[1]!],
    collections: [TITLES[2]!],
    trackers: ['anilist'],
  }),
};

/** The library, the lists and the history with every title and number as long as it can come. */
const longLists: Answers = {
  local_roots_list: (): LibraryRoot[] =>
    TITLES.slice(0, 3).map((title, at) => ({
      id: at + 1,
      path: `/run/media/user/${'a-folder-with-a-very-long-name/'.repeat(6)}${at}`,
      label: title,
      enabled: at !== 1,
      last_scanned_at: null,
      files: 1_234_567,
      bytes: 98_765_432_109_876,
    })),
  local_shows: (): LocalShow[] =>
    longCards().map((card, at) => ({
      card,
      makeup: {
        folders: [{ root_id: 1 + (at % 3), bytes: 9_876_543_210_987 }],
        resolutions: ['2160p', '1080p', '720p'],
        dual_audio: true,
      },
      watched: 99_999,
    })),
  local_unmatched_list: (): LocalGroup[] =>
    TITLES.map((title, at) => ({
      id: at + 1,
      root_id: 1,
      rel_path: `${'A folder in a folder/'.repeat(8)}${title}`,
      parsed_title: title,
      parsed_season: null,
      parsed_part: null,
      parsed_year: null,
      inferred_kind: 'series',
      anilist_id: null,
      match_status: at % 2 ? 'needs_review' : 'unmatched',
      confidence: null,
      manual: false,
      updated_at: 1,
    })),
  /** Twenty at noon of the third day, and one now and then. */
  catalog_schedule: ({ from }): CatalogSchedule => ({
    shows: Array.from({ length: 28 }, (_, at) => ({
      ...((card) => ({ ...card, show: { ...card.show, anilist_id: at + 1 } }))(longCards()[at % TITLES.length]!),
      airing: { episode: 100_001, at: Number(from) + (at < 20 ? 10 : at - 20) * 6 * 60 * 60 },
    })),
    fetched_at: now(),
    stale: false,
  }),
  library_list: ({ filter }): LibraryList => {
    const now = Math.floor(Date.now() / 1000);
    return {
      counts: {
        watching: 100_000,
        planning: 100_000,
        completed: 100_000,
        rewatching: 100_000,
        paused: 100_000,
        dropped: 0,
      },
      entries: TITLES.map((title, at) => ({
        show: { anilist_id: at + 1, title, info: { ...titled(at + 1, title), episodes_total: 100_000 } },
        entry: libraryEntry(statusIn(filter), 99_999, {
          score: 100,
          started_on: '2026-09-30',
          finished_on: '2026-09-30',
          rewatches: 100_000,
          notes: title,
        }),
        added_at: now - at,
        last_watched_at: now - at,
        next: '100000',
        file_id: at + 1,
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
      file_id: at % 3 === 2 ? null : at + 1,
      position: at % 2 ? 5_000 : 0,
      duration: at % 2 ? 1_000_000 : null,
      watched: at % 2 === 0,
    })),
    next: null,
  }),
};

const worst: Answers = {
  ...trackersMock({
    accounts: (['anilist', 'mal'] as const).map((tracker) => ({
      ...accountFixture(tracker),
      username: TITLES[1]!.replaceAll(' ', ''),
      // One has had its first sync, the other is asked about it.
      last_synced_at: tracker === 'mal' ? now() - 400 * 24 * 3600 : null,
      signed_in_until: now() + 3 * 24 * 3600,
    })),
    comparison: { only_here: 12_345, only_there: 23_456, equal: 34_567, different: 1, unmatched: 1234 },
    queues: (['anilist', 'mal'] as const).map((tracker) => ({
      ...queueFixture(tracker),
      error: error('tracker.rate_limited', { seconds: '3600' }, true),
      waiting: 12_345,
      failed: Array.from({ length: 1234 }, (_, at) => {
        const title = TITLES[at % TITLES.length]!;
        return {
          show: { anilist_id: at + 1, title, info: titled(at + 1, title) },
          error: at % 2 ? 'tracker.rejected' : 'tracker.network',
          retry_at: at % 3 ? now() + at * 3600 : null,
        };
      }),
    })),
  }),
  notifications_list: (): NotificationItem[] =>
    Array.from({ length: 200 }, (_, at) => {
      const title = TITLES[at % TITLES.length]!;
      return {
        id: 200 - at,
        notice: at % 2 ? { kind: 'new_files', count: 1_234_567 } : { kind: 'aired', episode: 100_000 },
        show: { anilist_id: at + 1, title, info: titled(at + 1, title) },
        created_at: now() - at * 40_000,
        read: false,
      };
    }),
  stats_overview: (): StatsOverview => {
    const names = Array.from({ length: 10 }, (_, at) => `${TITLES[at % TITLES.length]} ${at}`);
    const shares = names.map((name, at) => ({ name, seconds: 1_000_000_000 / (at + 1) }));
    return {
      watched: {
        seconds: 1_234_567_890,
        episodes: 1_234_567,
        shows: 123_456,
        finished: 123_456,
        streak: 12_345,
        longest_streak: 12_345,
        days: statsFixture().watched.days.map(({ day }) => ({ day, seconds: 86_400 })),
        genres: shares,
        formats: shares,
        studios: shares,
        years: shares,
        scores: Array.from({ length: 10 }, (_, at) => ({ score: 10 * (at + 1), shows: 1_234_567 })),
      },
      most_watched: longCards().map(({ show }, at) => ({ show, seconds: 1_000_000_000 / (at + 1), episodes: 99_999 })),
    };
  },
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
  catalog_search_own: () => ({ on_disk: longCards(), on_list: longCards() }),
  catalog_search: (): SearchResults => ({
    shows: longCards().map((card, at) => ({ ...card, show: { ...card.show, anilist_id: at + 101 } })),
    studios: TITLES.map((name, at) => ({ id: at + 1, name })),
    people: TITLES.map((name, at) => ({ id: at + 1, name, image_url: null })),
  }),
  catalog_discover: () => ({ shows: longCards(), current_page: 1, has_next_page: false, total: TITLES.length }),
  catalog_studio: ({ id }): StudioPage => ({
    studio: { id: Number(id), name: TITLES[1]!, animation: false, has_next_page: false },
    shows: longCards(),
  }),
  catalog_staff: ({ id }): StaffPage => ({
    staff: {
      person: longPerson(Number(id)),
      occupations: ['Voice Actor', 'Director', 'Original Character Designer', TITLES[1]!],
      voiced: TITLES.map((name, at) => ({
        anilist_id: (at % 3) + 1,
        role: null,
        character: { id: at + 1, name, image_url: null },
      })),
      worked: TITLES.map((role, at) => ({ anilist_id: at + 1, role })),
      has_next_page: false,
    },
    shows: longCards(),
  }),
  catalog_character: ({ id }): CharacterPage => ({
    character: {
      character: longPerson(Number(id)),
      roles: TITLES.map((_, at) => ({
        anilist_id: at + 1,
        role: at % 2 ? 'SUPPORTING' : null,
        voices: TITLES.map((name, of) => ({
          person: { id: at * 10 + of, name, image_url: null },
          language: of % 2 ? 'Portuguese (Brazil)' : null,
        })),
      })),
      has_next_page: false,
    },
    shows: longCards(),
  }),
  catalog_filters: () => ({
    genres: [...filtersFixture.genres, TITLES[1]],
    tags: Array.from({ length: 400 }, (_, at) => ({
      name: at % 9 === 0 ? `${TITLES[at % 2]} ${at}` : `Tag ${at}`,
      category: at % 40 === 0 ? TITLES[1] : `Theme-${at % 20}`,
      description: null,
    })),
  }),
  history_recent_searches: () => TITLES.filter(Boolean),
  catalog_show: ({ show }) => ({
    ...crowded(show as WantedShow),
    episodes: [
      { episode: '1089.5', position: 4324, duration: 8620, watched: false, resume_at: 4324 },
      { episode: '1088', position: 8600, duration: 8620, watched: true, resume_at: null },
    ],
  }),
  library_export: () => ({
    file: `/home/user/${'a-folder-with-a-very-long-name/'.repeat(6)}library.json`,
    shows: 123_456,
    history: 1_234_567,
  }),
};

const nothing = () => ({ shows: [], fetched_at: now(), stale: false });

const empty: Answers = {
  library_list: (): LibraryList => ({
    counts: noCounts(),
    entries: [],
  }),
  history_list: (): HistoryPage => ({ items: [], next: null }),
  notifications_list: () => [],
  stats_overview: (): StatsOverview => ({
    watched: {
      seconds: 0,
      episodes: 0,
      shows: 0,
      finished: 0,
      streak: 0,
      longest_streak: 0,
      days: [],
      genres: [],
      formats: [],
      studios: [],
      years: [],
      scores: [],
    },
    most_watched: [],
  }),
  catalog_search_metadata: () => [],
  catalog_search_own: () => ({ on_disk: [], on_list: [] }),
  catalog_search: () => ({ shows: [], studios: [], people: [] }),
  catalog_discover: () => ({ shows: [], current_page: 1, has_next_page: false, total: 0 }),
  history_recent_searches: () => [],
  ...home((id) => rowOf(id, [])),
  catalog_schedule: nothing,
  catalog_taste: noTaste,
  local_availability: () => [],
  local_shows: () => [],
  local_roots_list: () => [],
};

/** A library of 2,000 shows, all of them on this computer and on a list. */
function large(): Answers {
  const shows = largeShows();
  const at = now();
  const info = (show: LargeShow): ShowInfo => ({ ...titled(show.anilist_id, show.title), ...show });
  const named = (show: LargeShow) => ({ anilist_id: show.anilist_id, title: show.title, info: info(show) });
  const on = (status: LibraryStatus) => shows.filter((show) => show.list === status);
  const counts: LibraryList['counts'] = {
    watching: on('watching').length,
    planning: on('planning').length,
    completed: on('completed').length,
    rewatching: 0,
    paused: on('paused').length,
    dropped: on('dropped').length,
  };
  const card = (show: LargeShow): ShowCard => ({
    ...cardOf(named(show)),
    availability: diskOf(show.episodes_total ?? 1),
    status: show.list,
    next: {
      episode: String(show.progress + 1),
      file_id: show.anilist_id,
      position: show.list === 'watching' ? 300 : 0,
      duration: show.list === 'watching' ? 1_440 : null,
      mode: null,
      new: false,
    },
  });
  const all = shows.map(card);
  /** As many as the host gives of each (`crates/catalog/src/rows.rs`). */
  const inRow = (id: RowId): ShowCard[] => {
    if (id === 'continue') return on('watching').map(card);
    if (id === 'up_next') return on('paused').map(card);
    if (id === 'ready_to_start') return on('planning').map(card);
    if (id === 'rewatch') return on('completed').slice(0, 30).map(card);
    if (id === 'top10') return largeTrending(shows).slice(0, 10).map(card);
    if (id.startsWith('genre:')) {
      return shows
        .filter((show) => show.genres.includes(id.slice('genre:'.length)))
        .slice(0, 30)
        .map(card);
    }
    if (id.startsWith('because:')) return shows.slice(200, 220).map(card);
    if (id === 'airing_today') {
      return largeSeason(shows)
        .slice(0, 8)
        .map((show) => ({ ...card(show), airing: { episode: 3, at: at + 3600 } }));
    }
    return largeSeason(shows).map(card);
  };
  return {
    ...home((id) => rowOf(id, inRow(id))),
    catalog_taste: (): CatalogTaste => ({
      because: on('completed').slice(0, 2).map(named),
      genres: ['Drama', 'Mystery', 'Fantasy'],
      collections: [],
      trackers: [],
    }),
    catalog_discover: ({ filter }) => discoverFixture(filter as DiscoverQuery, all),
    catalog_search_own: ({ text }) => ownFixture(all, String(text)),
    catalog_search: ({ text }): SearchResults => ({
      ...foundFixture(String(text)),
      shows: ownFixture(all, String(text)).on_disk,
    }),
    catalog_show: ({ show }): CatalogShow => {
      const known = catalogFixture(show as WantedShow);
      const found = shows.find(({ anilist_id }) => anilist_id === known.anilist_id);
      if (!found) return known;
      return { ...known, title: found.title, info: info(found), library: libraryEntry(found.list, found.progress) };
    },
    library_list: ({ filter }): LibraryList => ({
      counts,
      entries: on(statusIn(filter)).map((show) => ({
        show: named(show),
        entry: libraryEntry(show.list, show.progress, { score: show.score }),
        added_at: at - show.added,
        last_watched_at: show.progress > 0 ? at - show.added : null,
        next: null,
        file_id: null,
        started: false,
        mode: 'sub',
        new: false,
      })),
    }),
    local_shows: (): LocalShow[] =>
      shows.map((show) => ({
        card: { ...card(show), availability: diskOf(show.format === 'MOVIE' ? 1 : (show.episodes_total ?? 1)) },
        makeup: {
          folders: [{ root_id: 1, bytes: 850_000_000 * (show.episodes_total ?? 1) }],
          resolutions: [show.anilist_id % 3 ? '1080p' : '720p'],
          dual_audio: show.anilist_id % 4 === 0,
        },
        watched: show.progress,
      })),
    local_unmatched_list: (): LocalGroup[] =>
      shows.slice(0, 400).map((show) => ({
        id: show.anilist_id,
        root_id: 1,
        rel_path: `Unsorted/${show.title}`,
        parsed_title: show.title,
        parsed_season: null,
        parsed_part: null,
        parsed_year: null,
        inferred_kind: 'series',
        anilist_id: null,
        match_status: 'unmatched',
        confidence: null,
        manual: false,
        updated_at: 1,
      })),
    local_availability: (): LocalShowSummary[] =>
      shows.map((show) => ({
        anilist_id: show.anilist_id,
        availability: {
          episode_count: show.format === 'MOVIE' ? 0 : (show.episodes_total ?? 0),
          movie_count: show.format === 'MOVIE' ? 1 : 0,
          extra_count: 0,
          has_files: true,
          last_added_at: at - show.added,
          total_bytes: 850_000_000 * (show.episodes_total ?? 1),
          missing_count: 0,
        },
        info: info(show),
      })),
  };
}

const unreached = (service: 'anilist', code: string) => () => {
  queueMicrotask(() => void emit('moonreel://app/connection', { service, online: false }));
  return Promise.reject(error(code, undefined, true));
};

const offline: Answers = {
  catalog_search_metadata: unreached('anilist', 'catalog.network'),
  catalog_search: unreached('anilist', 'catalog.network'),
  catalog_discover: unreached('anilist', 'catalog.network'),
  catalog_filters: unreached('anilist', 'catalog.network'),
  catalog_check_connection: unreached('anilist', 'catalog.network'),
  catalog_schedule: unreached('anilist', 'catalog.network'),
  ...home(unknown, unreached('anilist', 'catalog.network')),
};

const THREE_DAYS_S = 3 * 24 * 60 * 60;

/** A show without an ID has nothing of AniList's to be old. */
const aged = (show: CatalogShow): CatalogShow =>
  show.anilist_id === null ? show : { ...show, stale: true, fetched_at: Math.floor(Date.now() / 1000) - THREE_DAYS_S };

/** AniList cannot be reached: what was cached is shown. */
const stale: Answers = {
  catalog_show: ({ show, refresh }) =>
    refresh ? Promise.reject(error('catalog.network', undefined, true)) : aged(catalogFixture(show as WantedShow)),
  ...home((id) => ({ ...rowFixture(id), stale: !isOwn(id) }), fails(error('catalog.network', undefined, true))),
};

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
  ...updateScenarios,
  worst: { answers: worst, storage: { unread_notifications: 1234 } },
  empty: { answers: empty, storage: { unread_notifications: 0 } },
  /** 2,000 shows on the lists and on this computer. */
  large: { answers: large() },
  /** Someone who has not watched anything yet. */
  'nothing-started': {
    answers: {
      ...home((id) => (isOwn(id) ? rowOf(id, []) : rowFixture(id))),
      catalog_taste: noTaste,
      local_availability: () => [],
      local_shows: () => [],
      local_roots_list: () => [],
    },
  },
  stale: { answers: stale },
  offline: { answers: offline },
  slow: {
    answers: {
      catalog_schedule: never,
      local_shows: never,
      catalog_rows: never,
      catalog_taste: never,
      catalog_search_metadata: never,
      catalog_search: never,
      catalog_discover: never,
      catalog_filters: never,
      catalog_rematch: never,
      library_list: never,
      history_list: never,
    },
  },
  'lists-fail': {
    answers: {
      library_list: fails(error('storage.io', undefined, true)),
      local_shows: fails(error('storage.io', undefined, true)),
      history_list: fails(error('storage.io', undefined, true)),
    },
  },
  'listings-fail': {
    answers: {
      ...home(unknown, fails(error('catalog.network', undefined, true))),
      catalog_schedule: fails(error('catalog.network', undefined, true)),
    },
  },
  /** Both trackers signed in, one of them with trouble. */
  'trackers-connected': {
    answers: trackersMock({
      accounts: [
        { ...accountFixture('anilist'), last_synced_at: now() - 12 * 60 },
        { ...accountFixture('mal'), last_synced_at: now() - 9 * 3600 },
      ],
      queues: [
        { ...queueFixture('anilist'), waiting: 1 },
        {
          ...queueFixture('mal'),
          error: error('tracker.network', undefined, true),
          failed: [
            { show: homeShowFixture(1), error: 'tracker.rejected', retry_at: null },
            { show: homeShowFixture(2), error: 'tracker.network', retry_at: now() + 25 * 60 },
          ],
        },
      ],
      conflicts: [
        {
          id: 1,
          tracker: 'anilist',
          anilist_id: 34,
          kind: 'diverged',
          local_json: JSON.stringify(
            libraryEntry('completed', 24, {
              score: 90,
              finished_on: '2026-09-12',
              rewatches: 1,
              notes: 'Worth a second look.',
              collections: ['Rainy days'],
            }),
          ),
          remote_json: JSON.stringify(
            libraryEntry('rewatching', 6, { score: 75, finished_on: '2026-09-14', rewatches: 1, private: true }),
          ),
          created_at: now() - 3600,
        },
      ],
      missing: { mal: [homeShowFixture(36), homeShowFixture(37)] },
    }),
  },
  /** Both trackers signed in, and nothing synced yet. */
  'trackers-new': { answers: trackersMock({ accounts: [accountFixture('anilist'), accountFixture('mal')] }) },
  /** MyAnimeList alone. */
  'trackers-mal': {
    answers: trackersMock({ accounts: [{ ...accountFixture('mal'), last_synced_at: now() - 9 * 3600 }] }),
  },
  /** MyAnimeList alone, which has taken back the client. */
  'trackers-revoked': { answers: trackersMock({ accounts: [{ ...accountFixture('mal'), status: 'client_revoked' }] }) },
  /** A build of Moonreel that is registered with no tracker. */
  'trackers-own-client': { answers: trackersMock({ builtIn: false }) },
  'home-fails': { answers: { catalog_rows: fails(error('storage.io', undefined, true)) } },
  'rematch-fails': { answers: { catalog_rematch: fails(error('storage.io', undefined, true)) } },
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
        command: 'sudo apt install mpv ffmpeg',
        family: 'debian',
      }),
    },
  },
  'no-pictures': { pictures: false },
  /** An installation that has not been through the first run. */
  'setup-new': { setup: { record: { completed: false, notice_accepted: false } } },
  'transfer-fails': {
    answers: {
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
    },
  },
} satisfies Record<string, Scenario>;

export type ScenarioName = keyof typeof scenarios;

/** The parts of the named scenarios, those of a later one over those of an earlier one. */
export function scenario(names: readonly string[]): {
  answers: Answers;
  player: PlayerScene;
  pictures: boolean;
  setup: SetupScene;
  storage: StorageScene;
  update: AppUpdateScene;
} {
  const chosen = names.map((name) => (scenarios as Record<string, Scenario>)[name] ?? {});
  return {
    answers: Object.assign({}, ...chosen.map((one) => one.answers)) as Answers,
    player: Object.assign({}, ...chosen.map((one) => one.player)) as PlayerScene,
    pictures: chosen.every((one) => one.pictures !== false),
    setup: Object.assign({}, ...chosen.map((one) => one.setup)) as SetupScene,
    storage: Object.assign({}, ...chosen.map((one) => one.storage)) as StorageScene,
    update: Object.assign({}, ...chosen.map((one) => one.update)) as AppUpdateScene,
  };
}
