// SPDX-License-Identifier: GPL-3.0-or-later
// What the host answers about rows of Home, the filtered catalog, the schedule, studios and people, for
// `npm run dev:mock` and the tests of the screens.
import type { CatalogRow } from '../bindings/CatalogRow';
import type { CatalogSchedule } from '../bindings/CatalogSchedule';
import type { CatalogTaste } from '../bindings/CatalogTaste';
import type { CharacterPage } from '../bindings/CharacterPage';
import type { DiscoverPage } from '../bindings/DiscoverPage';
import type { DiscoverQuery } from '../bindings/DiscoverQuery';
import type { Filters } from '../bindings/Filters';
import type { LibraryStatus } from '../bindings/LibraryStatus';
import type { OwnResults } from '../bindings/OwnResults';
import type { Person } from '../bindings/Person';
import type { PersonRef } from '../bindings/PersonRef';
import type { RowId } from '../bindings/RowId';
import type { SearchResults } from '../bindings/SearchResults';
import type { ShowCard } from '../bindings/ShowCard';
import type { ShowInfo } from '../bindings/ShowInfo';
import type { StaffPage } from '../bindings/StaffPage';
import type { StudioPage } from '../bindings/StudioPage';
import type { TrackerKind } from '../bindings/TrackerKind';
import type { Voice } from '../bindings/Voice';
import type { VoicedCharacter } from '../bindings/VoicedCharacter';
import { continueFixture, homeShowFixture, listingsFixture } from './catalog';

const HOUR_S = 60 * 60;
const DAY_S = 24 * HOUR_S;

/** Shows with files, by how many, and those on a list. */
export const ON_DISK: Record<number, number> = { 1: 4, 2: 5, 5: 12, 33: 12 };
const ON_LIST: Record<number, LibraryStatus> = { 5: 'planning', 33: 'watching', 34: 'completed', 35: 'completed' };

export const cardOf = (show: ShowCard['show'], more: Partial<ShowCard> = {}): ShowCard => {
  const files = ON_DISK[show.anilist_id];
  return {
    show,
    availability: files
      ? {
          episode_count: files,
          movie_count: 0,
          extra_count: 0,
          has_files: true,
          last_added_at: Math.floor(Date.now() / 1000) - DAY_S,
          total_bytes: files * 850_000_000,
          missing_count: 0,
        }
      : null,
    status: ON_LIST[show.anilist_id] ?? null,
    next: {
      episode: '1',
      file_id: files ? show.anilist_id * 100 + 1 : null,
      position: 0,
      duration: null,
      mode: null,
      new: false,
    },
    airing: null,
    ...more,
  };
};

export const infoCard = (info: ShowInfo): ShowCard =>
  cardOf({ anilist_id: info.anilist_id, title: info.title_english ?? '', info });

export const showCardFixture = (anilist: number, more?: Partial<ShowCard>): ShowCard =>
  cardOf(homeShowFixture(anilist), more);

/** What the catalog of AniList holds here. */
const LISTED: readonly ShowInfo[] = Array.from({ length: 50 }, (_, at) => homeShowFixture(at + 1).info!);

const cards = (...ids: number[]) => ids.map((id) => showCardFixture(id));

export const continuedFixture = (): ShowCard[] => continueFixture().map(({ show, ...more }) => cardOf(show, more));

const today = (id: number, episode: number, inSeconds: number) =>
  showCardFixture(id, { airing: { episode, at: Math.floor(Date.now() / 1000) + inSeconds } });

/** The shows of a row, and whether AniList was asked for them. */
function rowOf(id: RowId): { shows: ShowCard[]; asked: boolean } {
  const listing = (list: 'trending' | 'season') => listingsFixture()[list].map(infoCard);
  if (id.startsWith('because:')) return { shows: cards(41, 42, 43, 44, 45, 46), asked: true };
  if (id.startsWith('genre:')) return { shows: cards(33, 34, 36, 37, 47, 48), asked: true };
  switch (id) {
    case 'continue':
      return { shows: continuedFixture(), asked: false };
    case 'up_next':
      return {
        shows: [
          showCardFixture(33, {
            next: { episode: '12', file_id: 3312, position: 0, duration: null, mode: 'sub', new: false },
          }),
        ],
        asked: false,
      };
    case 'new_on_disk':
      return { shows: cards(5, 2, 1, 33), asked: false };
    case 'ready_to_start':
      return { shows: cards(5), asked: false };
    case 'rewatch':
      return { shows: cards(34, 35), asked: false };
    case 'trending':
      return { shows: listing('trending'), asked: true };
    case 'top10':
      return { shows: listing('trending').slice(0, 10), asked: true };
    case 'season':
      return { shows: listing('season'), asked: true };
    case 'popular':
      return { shows: cards(1, 31, 34, 35, 32, 49, 50), asked: true };
    case 'recommended':
      return { shows: cards(36, 37, 47, 48, 49), asked: true };
    case 'favourites':
      return { shows: cards(1, 34), asked: true };
    case 'favourites_on_disk':
      return { shows: cards(1), asked: false };
    case 'suggested':
      return { shows: cards(49, 50, 48, 47), asked: false };
    case 'upcoming':
      return { shows: cards(3, 27, 28), asked: true };
    case 'airing_today':
      return { shows: [today(2, 5, -HOUR_S), today(4, 6, 2 * HOUR_S)], asked: true };
    default:
      return { shows: cards(3), asked: true };
  }
}

export function rowFixture(id: RowId): CatalogRow {
  const { shows, asked } = rowOf(id);
  return { id, shows, fetched_at: asked ? Math.floor(Date.now() / 1000) : null, stale: false };
}

/** A few shows on every day but the last. */
export function scheduleFixture(from: number, to: number): CatalogSchedule {
  const shows: ShowCard[] = [];
  const airing = [2, 21, 22, 23, 24, 25, 26, 27, 28, 29, 41, 42];
  for (let at = from + 9 * HOUR_S, index = 0; at < to - DAY_S; at += 11 * HOUR_S, index += 1) {
    shows.push(showCardFixture(airing[index % airing.length], { airing: { episode: 1 + (index % 12), at } }));
  }
  return { shows, fetched_at: Math.floor(Date.now() / 1000), stale: false };
}

export const filtersFixture: Filters = {
  genres: [
    'Action',
    'Adventure',
    'Comedy',
    'Drama',
    'Ecchi',
    'Fantasy',
    'Horror',
    'Mahou Shoujo',
    'Mecha',
    'Music',
    'Mystery',
    'Psychological',
    'Romance',
    'Sci-Fi',
    'Slice of Life',
    'Sports',
    'Supernatural',
    'Thriller',
  ],
  tags: [
    { name: 'Found Family', category: 'Theme-Slice of Life', description: 'People who choose each other as kin.' },
    { name: 'Lighthouse', category: 'Setting-Scene', description: 'Set at a light by the sea.' },
    { name: 'Time Skip', category: 'Setting-Time', description: null },
  ],
};

/** Whether some words are in one of the titles of a show. */
export function named(show: ShowInfo, text: string): boolean {
  const titles = [show.title_english, show.title_romaji, show.title_native].filter(Boolean).join(' ');
  return titles.toLowerCase().includes(text.trim().toLowerCase());
}

/** What `search` finds in these shows, as the host groups it. */
export const ownFixture = (shows: readonly ShowCard[], text: string): OwnResults => {
  const found = shows.filter(({ show }) => show.info && named(show.info, text));
  return {
    on_disk: found.filter(({ availability }) => availability?.has_files).slice(0, 6),
    on_list: found.filter(({ availability, status }) => status && !availability?.has_files).slice(0, 6),
  };
};

export const foundFixture = (text: string): SearchResults => {
  const has = ({ name }: { name: string }) => name.toLowerCase().includes(text.trim().toLowerCase());
  return {
    shows: LISTED.filter((show) => named(show, text))
      .slice(0, 8)
      .map(infoCard),
    studios: [
      { id: 44, name: 'Studio Breakwater' },
      { id: 45, name: 'Lantern Works' },
    ].filter(has),
    people: [
      { id: 12, name: 'Hana Mori', image_url: null },
      { id: 16, name: 'Ada Lanternfield', image_url: null },
    ].filter(has),
  };
};

const within = (value: number | null, from?: number | null, to?: number | null) =>
  (from == null && to == null) || (value !== null && value >= (from ?? 0) && value <= (to ?? Infinity));
const among = (value: string | null, some?: readonly string[]) => !some?.length || some.includes(value ?? '');

/** Fewer than the host asks AniList for at once, so that the made shows fill more than one page. */
export const DISCOVERED = 24;

/** The shows that pass, in their own order whatever the sort. */
export function discoverFixture(filter: DiscoverQuery, all: readonly ShowCard[] = LISTED.map(infoCard)): DiscoverPage {
  const shows = all.filter(({ show: { info }, availability, status }) => {
    if (!info) return false;
    return (
      named(info, filter.search ?? '') &&
      (filter.genres ?? []).every((genre) => info.genres.includes(genre)) &&
      (filter.tags ?? []).every((tag) => info.tags.some(({ name }) => name === tag)) &&
      among(info.format, filter.formats) &&
      among(info.status, filter.statuses) &&
      among(info.source, filter.sources) &&
      (!filter.season || info.season === filter.season) &&
      (!filter.year || info.season_year === filter.year) &&
      within(info.score, filter.score_from, filter.score_to) &&
      within(info.episodes_total, filter.episodes_from, filter.episodes_to) &&
      within(info.duration_min, filter.minutes_from, filter.minutes_to) &&
      (!filter.on_disk || availability?.has_files) &&
      (filter.in_list == null || (status !== null) === filter.in_list)
    );
  });
  const page = filter.page ?? 1;
  const end = page * DISCOVERED;
  return {
    shows: shows.slice(end - DISCOVERED, end),
    current_page: page,
    has_next_page: end < shows.length,
    total: shows.length,
  };
}

const keeper: PersonRef = { id: 11, name: 'The Keeper', image_url: null };
const sailor: PersonRef = { id: 14, name: 'The Last Sailor', image_url: null };
const voice = (id: number, name: string, language: string): Voice => ({
  person: { id, name, image_url: null },
  language,
});
const voices = [voice(12, 'Hana Mori', 'Japanese'), voice(13, 'Ada Field', 'English')];

export const castFixture: VoicedCharacter[] = [
  { character: keeper, role: 'MAIN', voices },
  { character: sailor, role: 'SUPPORTING', voices: voices.slice(0, 1) },
];

export const studioFixture = (id: number): StudioPage => ({
  studio: { id, name: 'Studio Breakwater', animation: true, has_next_page: false },
  shows: cards(1, 2, 3, 34),
});

const person = (id: number, name: string, native_name: string, description: string): Person => ({
  id,
  name,
  native_name,
  image_url: null,
  description,
});

export const staffFixture = (id: number): StaffPage => ({
  staff: {
    person: person(id, 'Hana Mori', '森はな', 'Born by the sea.\n\nOn stage since 2009.'),
    occupations: ['Voice Actor'],
    voiced: [
      { anilist_id: 1, role: 'MAIN', character: keeper },
      { anilist_id: 2, role: 'MAIN', character: keeper },
      { anilist_id: 34, role: 'SUPPORTING', character: sailor },
    ],
    worked: [{ anilist_id: 1, role: 'Theme Song Performance (OP)' }],
    has_next_page: false,
  },
  shows: cards(1, 2, 34),
});

export const characterFixture = (id: number): CharacterPage => ({
  character: {
    character: person(id, 'The Keeper', '灯台守', 'Has kept the light for as long as anyone remembers.'),
    roles: [
      { anilist_id: 1, role: 'MAIN', voices },
      { anilist_id: 3, role: 'SUPPORTING', voices: voices.slice(0, 1) },
    ],
    has_next_page: false,
  },
  shows: cards(1, 3),
});

export const rowsMock = (trackers: () => TrackerKind[]) => ({
  catalog_taste: (): CatalogTaste => ({
    because: [homeShowFixture(1)],
    genres: ['Drama', 'Mystery', 'Fantasy'],
    collections: ['Rainy days'],
    trackers: trackers(),
  }),
  catalog_schedule: ({ from, to }: Record<string, unknown>) => scheduleFixture(Number(from), Number(to)),
  catalog_filters: () => filtersFixture,
  catalog_discover: ({ filter }: Record<string, unknown>) => discoverFixture(filter as DiscoverQuery),
  catalog_search_own: ({ text }: Record<string, unknown>) =>
    ownFixture(cards(...Object.keys({ ...ON_DISK, ...ON_LIST }).map(Number)), String(text)),
  catalog_search: ({ text }: Record<string, unknown>): SearchResults | null => foundFixture(String(text)),
  catalog_studio: ({ id }: Record<string, unknown>) => studioFixture(Number(id)),
  catalog_staff: ({ id }: Record<string, unknown>) => staffFixture(Number(id)),
  catalog_character: ({ id }: Record<string, unknown>) => characterFixture(Number(id)),
  catalog_cast: () => castFixture,
  catalog_open_link: () => null,
});
