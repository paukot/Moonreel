// SPDX-License-Identifier: GPL-3.0-or-later
// A library of 2,000 made-up shows, the same each time. `?mock=large` shows it, and
// scripts/perf.mjs puts it into the database of a built app. That script reads this file in Node,
// which finds no import of the page's: only types may be imported here.
import type { LibraryStatus } from '../bindings/LibraryStatus';
import type { ShowInfo } from '../bindings/ShowInfo';

const COUNT = 2_000;
/** The largest that the host gives of AniList's lists (`crates/catalog/src/anilist/queries.rs`). */
const SEASON_COUNT = 50;
const TRENDING_COUNT = 20;

const HOUR_S = 60 * 60;
const DAY_S = 24 * HOUR_S;

const FIRST = ['Quiet', 'Copper', 'Salt', 'Winter', 'Lantern', 'Paper', 'Glass', 'Northern', 'Last', 'Hollow', 'Tidal'];
const SECOND = ['Harbour', 'Orchard', 'Signal', 'Ferry', 'Observatory', 'Kitchen', 'Archive', 'Meadow', 'Railway'];
const REST = [
  '',
  '',
  ': Second Watch',
  ' and the Keeper of the Island That Moved',
  ' at Night',
  ' Season 2',
  ' no Uta',
];
const FORMATS = ['TV', 'TV', 'TV', 'TV', 'MOVIE', 'OVA', 'ONA', 'SPECIAL'];
const SEASONS = ['WINTER', 'SPRING', 'SUMMER', 'FALL'];
const GENRES = ['Action', 'Adventure', 'Comedy', 'Drama', 'Fantasy', 'Mystery', 'Romance', 'Sci-Fi', 'Slice of Life'];
const COLORS = ['#2f4858', '#7a4a35', '#8c3b3b', '#3d5a40', '#5b4b8a', null];

const pick = <T>(from: readonly T[], at: number): T => from[at % from.length];

export type LargeShow = Pick<
  ShowInfo,
  | 'anilist_id'
  | 'format'
  | 'status'
  | 'episodes_total'
  | 'season'
  | 'season_year'
  | 'genres'
  | 'score'
  | 'synopsis'
  | 'cover_color'
  | 'next_airing_episode'
  | 'next_airing_at'
> & {
  title: string;
  /** Its place on the user's lists. */
  list: LibraryStatus;
  /** How many of its episodes were watched. */
  progress: number;
  /** When it came to the list, in seconds before now. */
  added: number;
};

/** Forty shows on each of these. The other 1,840 are completed. */
const LISTS: Partial<Record<number, LibraryStatus>> = { 0: 'planning', 1: 'watching', 2: 'paused', 3: 'dropped' };

function show(id: number): LargeShow {
  const list = LISTS[id % 50] ?? 'completed';
  const format = pick(FORMATS, id);
  const episodes = format === 'MOVIE' ? 1 : pick([12, 13, 24, 26, 12, 51], id);
  const airs = id <= SEASON_COUNT;
  return {
    anilist_id: id,
    // The number keeps each title its own.
    title: `The ${pick(FIRST, id)} ${pick(SECOND, id * 7)}${pick(REST, id * 3)} ${id}`,
    format,
    status: airs ? 'RELEASING' : 'FINISHED',
    episodes_total: episodes,
    season: pick(SEASONS, id),
    season_year: 1990 + (id % 37),
    genres: [pick(GENRES, id), pick(GENRES, id + 4)],
    score: 40 + ((id * 17) % 60),
    synopsis: 'A keeper stays with the light after everyone else has left the rock. '.repeat(1 + (id % 4)).trim(),
    cover_color: pick(COLORS, id),
    next_airing_episode: airs ? 1 + (id % 12) : null,
    next_airing_at: airs ? Math.floor(Date.now() / 1000) + (id % 7) * DAY_S + HOUR_S : null,
    list,
    progress: list === 'completed' ? episodes : list === 'planning' ? 0 : Math.min(3, episodes - 1),
    added: id * HOUR_S,
  };
}

/** All of them, by their IDs from 1 on. The first ones air now. */
export const largeShows = (): LargeShow[] => Array.from({ length: COUNT }, (_, at) => show(at + 1));

/** What AniList's two lists of Home hold of them. */
export const largeSeason = (shows: LargeShow[]) => shows.slice(0, SEASON_COUNT);
export const largeTrending = (shows: LargeShow[]) => shows.slice(SEASON_COUNT, SEASON_COUNT + TRENDING_COUNT);
