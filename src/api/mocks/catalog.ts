// SPDX-License-Identifier: GPL-3.0-or-later
import type { CatalogEpisode } from '../bindings/CatalogEpisode';
import type { CatalogHome } from '../bindings/CatalogHome';
import type { CatalogShow } from '../bindings/CatalogShow';
import type { CharacterEntry } from '../bindings/CharacterEntry';
import type { HomeShow } from '../bindings/HomeShow';
import type { Recommendation } from '../bindings/Recommendation';
import type { Relation } from '../bindings/Relation';
import type { Rematch } from '../bindings/Rematch';
import type { ShowCard } from '../bindings/ShowCard';
import type { ShowInfo } from '../bindings/ShowInfo';
import type { SourceShow } from '../bindings/SourceShow';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { WantedShow } from '../bindings/WantedShow';

export const episodesFixture: EpisodeNumber[] = ['1', '2', '2.5', '3'];

export const searchFixture: SourceShow[] = [
  {
    source_ref: { provider: 'fixture', kind: { type: 'bridge', token: '1:a:1' } },
    title: 'The Lantern Keeper',
    anilist_id: 1,
    local_id: null,
    mal_id: 1,
  },
  {
    source_ref: { provider: 'fixture', kind: { type: 'fallback', query: 'lantern', index: 2, title: 'Paper Harbour' } },
    title: 'Paper Harbour',
    anilist_id: null,
    local_id: 7,
    mal_id: null,
  },
  {
    source_ref: { provider: 'fixture', kind: { type: 'bridge', token: '2:a:2' } },
    title: 'The Lantern Keeper: Second Watch',
    anilist_id: 2,
    local_id: null,
    mal_id: 2,
  },
];

/** The first show: one episode watched, the next one stopped in the middle. */
export const progressFixture: CatalogEpisode[] = [
  { episode: '2', position: 42, duration: 90, watched: false, resume_at: 42 },
  { episode: '1', position: 88, duration: 90, watched: true, resume_at: null },
];

/** A show AniList has been asked about. */
export const showInfoFixture = (anilist: number, title: string): ShowInfo => ({
  anilist_id: anilist,
  mal_id: anilist,
  title_romaji: title,
  title_english: title,
  title_native: null,
  synonyms: [],
  format: 'TV',
  status: 'FINISHED',
  episodes_total: 4,
  duration_min: 24,
  season: 'FALL',
  season_year: 2026,
  start_date: '2026-10-01',
  end_date: null,
  genres: ['Drama'],
  score: 81,
  synopsis: 'A keeper stays with the light.',
  cover_color: '#2f4858',
  next_airing_episode: null,
  next_airing_at: null,
  relations: [],
  studios: [],
  producers: [],
  source: null,
  popularity: null,
  favourites: null,
  hashtag: null,
  trailer: null,
  tags: [],
  characters: [],
  staff: [],
  recommendations: [],
  episode_titles: [],
  rankings: [],
  score_distribution: [],
  status_distribution: [],
  external_links: [],
  reviews: [],
  poster: true,
  banner: false,
});

const related = (anilist: number, relation: string, title: string, format: string): Relation => ({
  anilist_id: anilist,
  relation,
  title_romaji: title,
  title_english: title,
  format,
  cover_url: null,
  cover_color: '#2f4858',
});

const person = (name: string, role: string, id: number, voice?: { id: number; name: string }): CharacterEntry => ({
  id,
  name,
  role,
  image_url: null,
  va_id: voice?.id ?? null,
  va_name: voice?.name ?? null,
  va_lang: voice ? 'Japanese' : null,
  va_image_url: null,
});

const recommended = (anilist: number, rating: number): Recommendation => ({
  anilist_id: anilist,
  title_romaji: UNLISTED[anilist]!,
  title_english: UNLISTED[anilist]!,
  format: 'TV',
  episodes_total: 12,
  score: 74,
  cover_color: '#7a4a35',
  cover_url: null,
  rating,
});

const DAY_S = 24 * 60 * 60;

/** Where a show differs from the plain one: the first has relations, the second still airs. */
const DETAILS: Record<number, () => Partial<ShowInfo>> = {
  1: () => ({
    title_native: '灯台守',
    banner: true,
    synopsis:
      'A keeper stays with the light after everyone else has left the rock. Each night one more ship answers it. She writes them all down, until a name comes up that she has written before.',
    relations: [
      related(2, 'SEQUEL', 'The Lantern Keeper: Second Watch', 'TV'),
      related(3, 'SIDE_STORY', 'The Lantern Keeper: The Long Night', 'OVA'),
      related(4, 'CHARACTER', 'Harbour Lights', 'TV'),
    ],
    studios: [{ id: 44, name: 'Studio Breakwater' }],
    producers: [
      { id: 45, name: 'Lantern Works' },
      { id: null, name: 'Harbour Television' },
    ],
    source: 'MANGA',
    popularity: 128_400,
    favourites: 3_120,
    hashtag: '#LanternKeeper',
    trailer: { id: 'lantern-1', site: 'youtube' },
    tags: [
      { name: 'Lighthouse', rank: 96, is_spoiler: false },
      { name: 'Found Family', rank: 74, is_spoiler: false },
      { name: 'Time Skip', rank: 60, is_spoiler: true },
    ],
    characters: [
      person('The Keeper', 'MAIN', 11, { id: 12, name: 'Hana Mori' }),
      person('The Last Sailor', 'SUPPORTING', 14, { id: 12, name: 'Hana Mori' }),
      person('A gull', 'BACKGROUND', 17),
    ],
    staff: [
      { id: 16, name: 'Ada Lanternfield', role: 'Director', image_url: null },
      { id: null, name: 'Jo Tern', role: 'Music', image_url: null },
    ],
    recommendations: [21, 34, 5, 47].map((anilist, at) => recommended(anilist, 40 - at)),
    episode_titles: ['First light', 'The ship that answered', 'A name in the book'].map((title, at) => ({
      episode: String(at + 1),
      title,
    })),
    rankings: [
      { rank: 3, kind: 'RATED', format: 'TV', year: 2026, season: null, all_time: false },
      { rank: 41, kind: 'POPULAR', format: 'TV', year: null, season: null, all_time: true },
    ],
    score_distribution: [10, 20, 30, 40, 50, 60, 70, 80, 90, 100].map((score) => ({ score, amount: score * 12 })),
    status_distribution: [
      { status: 'CURRENT', amount: 1_200 },
      { status: 'PLANNING', amount: 5_400 },
      { status: 'COMPLETED', amount: 9_800 },
      { status: 'DROPPED', amount: 310 },
      { status: 'PAUSED', amount: 420 },
    ],
    external_links: [
      { site: 'Official Site', url: 'https://example.org/lantern', kind: 'INFO', language: 'Japanese' },
      { site: 'Twitter', url: 'https://example.org/lantern/news', kind: 'SOCIAL', language: null },
    ],
    reviews: [
      {
        id: 22,
        summary: 'Slow, and proud of it. Bring a blanket.',
        score: null,
        rating: 0,
        votes: 0,
        author: 'tidewatcher',
      },
      {
        id: 21,
        summary: 'A quiet show that trusts its viewers.',
        score: 90,
        rating: 31,
        votes: 34,
        author: 'harbourmaster',
      },
    ],
  }),
  2: () => ({
    status: 'RELEASING',
    episodes_total: 12,
    season_year: 2026,
    next_airing_episode: 5,
    next_airing_at: Math.floor(Date.now() / 1000) + 2 * DAY_S,
    // One sentence, longer than there is room for.
    synopsis:
      'The light burns again, and with it come back the ships that were counted in the first winter, each of them asking for the keeper by a name that nobody on the rock remembers having told them.',
    relations: [related(1, 'PREQUEL', 'The Lantern Keeper', 'TV')],
  }),
  // Still to air.
  3: () => ({
    format: 'OVA',
    status: 'NOT_YET_RELEASED',
    episodes_total: 1,
    season: 'WINTER',
    season_year: 2027,
    start_date: '2027-01-05',
    score: null,
    synopsis: 'The night the light went out, told by those who kept watch.',
    relations: [related(1, 'PARENT', 'The Lantern Keeper', 'TV')],
  }),
  // With a wide picture and without a word about them, and the other way round.
  4: () => ({ banner: true, synopsis: null }),
  21: () => ({ banner: true, cover_color: '#7a4a35', synopsis: 'Two sisters keep the tables.' }),
  22: () => ({ cover_color: '#8c3b3b', synopsis: null }),
  23: () => ({ cover_color: null, poster: false }),
  // The rest of the lists, of every length.
  31: () => ({ episodes_total: 28, status: 'RELEASING' }),
  32: () => ({ episodes_total: null, status: 'RELEASING' }),
  33: () => ({ episodes_total: 12 }),
  34: () => ({ episodes_total: 24 }),
  35: () => ({ episodes_total: 1, format: 'MOVIE' }),
  36: () => ({ episodes_total: 13 }),
  37: () => ({ episodes_total: 12 }),
};

/** The shows that are not among the results of a search. */
const UNLISTED: Record<number, string> = {
  3: 'The Lantern Keeper: The Long Night',
  4: 'Harbour Lights',
  5: 'Paper Harbour',
  21: 'Tide Tables',
  22: 'Signal Fire',
  23: 'The Quiet Quay',
  24: 'Nine Knots',
  25: 'The Cartographer’s Apprentice and the Island That Moved',
  26: 'Ebb',
  27: 'Moth Season',
  28: 'Letters to the Mainland',
  29: 'Copper Gulls',
  31: 'Lamp and Ledger',
  32: 'Salt Road',
  33: 'The Ninth Bell',
  34: 'Winter Ferry',
  35: 'One Night at the Mill',
  36: 'Glass Orchard',
  37: 'Low Water',
  41: 'A Bakery at World’s End',
  42: 'Driftwood Orchestra',
  43: 'Seven Rooms of Rain',
  44: 'The Clockmaker’s Second Son',
  45: 'Snow on the Signal Box',
  46: 'Kite Weather',
  47: 'The Understudy',
  48: 'Night Bus 12',
  49: 'Fern and Foil',
  50: 'Last Orders at the Harbour',
  999: 'The Lantern Keeper',
};

/** A show of an AniList list, airing at so many seconds from now where that is given. */
function listed(anilist: number, airs?: { episode: number; in: number }): ShowInfo {
  const title = searchFixture.find((result) => result.anilist_id === anilist)?.title ?? UNLISTED[anilist];
  const info = { ...showInfoFixture(anilist, title), ...DETAILS[anilist]?.() };
  if (!airs) return info;
  return {
    ...info,
    status: 'RELEASING',
    next_airing_episode: airs.episode,
    next_airing_at: Math.floor(Date.now() / 1000) + airs.in,
  };
}

/** The trending and season lists as AniList last gave them. On two days of the week nothing airs. */
export function listingsFixture(): CatalogHome {
  const fetched_at = Math.floor(Date.now() / 1000);
  const airing = [
    listed(2),
    listed(21, { episode: 3, in: 5 * DAY_S }),
    listed(22, { episode: 7, in: -3600 }),
    listed(23, { episode: 1, in: 9 * DAY_S }),
    ...[24, 25, 26, 27, 28, 29, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50].map((anilist, at) =>
      listed(anilist, { episode: at + 1, in: [1, 2, 3, 5][at % 4] * DAY_S }),
    ),
  ];
  return {
    trending: {
      shows: [listed(1), listed(2), ...airing.slice(1, 3), listed(31), listed(35), ...airing.slice(4, 8)],
      fetched_at,
      stale: false,
    },
    season: { shows: airing, fetched_at, stale: false },
  };
}

export const homeShowFixture = (anilist: number): HomeShow => {
  const info = listed(anilist);
  return { anilist_id: anilist, title: info.title_english ?? '', info };
};

/** In the middle of a show, at a new episode of another, and waiting for one of a third. */
export function continueFixture(): Pick<ShowCard, 'show' | 'next' | 'airing'>[] {
  const next = { position: 0, duration: null, mode: 'sub' as const, new: false };
  const waiting = listed(4, { episode: 6, in: 3 * DAY_S });
  return [
    {
      show: homeShowFixture(1),
      next: { ...next, episode: '2', file_id: 102, position: 42, duration: 90 },
      airing: null,
    },
    { show: homeShowFixture(2), next: { ...next, episode: '4', file_id: 204, new: true }, airing: null },
    {
      show: { anilist_id: 4, title: waiting.title_english ?? '', info: waiting },
      next: null,
      airing: { episode: 6, at: waiting.next_airing_at! },
    },
  ];
}

/** What AniList has under a title that fits more than one show. */
export const metadataFixture: ShowInfo[] = [
  showInfoFixture(1, 'The Lantern Keeper'),
  showInfoFixture(2, 'The Lantern Keeper: Second Watch'),
];

/** Another source result leaves a show with an ID what it is, and is a show of its own for one without. */
export function rematchFixture(show: WantedShow, to: Rematch): WantedShow {
  if ('anilist' in to) return to;
  const { anilist_id, local_id } = to.source;
  if ('anilist' in show) return show;
  if (anilist_id !== null) return { anilist: anilist_id };
  return local_id === null ? show : { local: local_id };
}

const fallback = (title: string, local_id: number): SourceShow => ({
  source_ref: { provider: 'fixture', kind: { type: 'fallback', query: 'harbour', index: local_id, title } },
  title,
  anilist_id: null,
  local_id,
  mal_id: null,
});

/** Results the source named without an ID, met in the `guessed` scenario. */
export const unmatchedFixture: SourceShow[] = [fallback('Harbor Lights', 8), fallback('Harbour After Dark', 9)];
/** The fourth show's address is the result its entry was guessed for. */
const GUESSED_FROM: SourceShow = { ...unmatchedFixture[0], anilist_id: 4, local_id: null };

export function catalogFixture(show: WantedShow): CatalogShow {
  const found = [...searchFixture, ...unmatchedFixture].find((result) =>
    'anilist' in show ? result.anilist_id === show.anilist : result.local_id === show.local,
  );
  const title = found?.title ?? ('anilist' in show ? UNLISTED[show.anilist] : undefined);
  const source = found ?? ('anilist' in show && show.anilist === GUESSED_FROM.anilist_id ? GUESSED_FROM : undefined);
  // A show without an ID is never asked about.
  const info =
    'anilist' in show && title ? { ...showInfoFixture(show.anilist, title), ...DETAILS[show.anilist]?.() } : null;
  return {
    anilist_id: 'anilist' in show ? show.anilist : null,
    local_id: 'local' in show ? show.local : null,
    title: title ?? '',
    source_title: source?.title ?? null,
    source_ref: source?.source_ref ?? null,
    episodes: 'anilist' in show && show.anilist === 1 ? progressFixture : [],
    info,
    library: null,
    // What the fifth has was there before its match.
    moves_along: 'anilist' in show && show.anilist !== 5,
    // The fourth is a guess from a title, met in the `guessed` scenario.
    needs_check: 'anilist' in show && show.anilist === 4,
    fetched_at: info ? 1_790_000_000 : null,
    stale: 'anilist' in show && !info,
  };
}
