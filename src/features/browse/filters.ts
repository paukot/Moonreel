// SPDX-License-Identifier: GPL-3.0-or-later
// What Browse is filtered by, as it stands in the address and as the host is asked for it (docs/02,
// Browse). All of it is in the address, so that Back and a link find the same list.
import type { DiscoverQuery } from '../../api/bindings/DiscoverQuery';
import type { StudioRef } from '../../api/bindings/StudioRef';
import { FORMATS, SEASONS, SOURCES, STATUSES } from '../show/facts';

export const COUNTRIES = ['JP', 'KR', 'CN', 'TW'] as const;
export type Country = (typeof COUNTRIES)[number];

export const SORTS = ['trending', 'popularity', 'score', 'newest', 'title'] as const;
export type Sort = (typeof SORTS)[number];

/** From and to, both included. Nothing at an end that is open. */
export type Range = readonly [from: number | null, to: number | null];
const ANY: Range = [null, null];

/** The ends of each scale. Beyond the last one there is no limit. */
export const SCALES = {
  score: { min: 0, max: 100, step: 5 },
  episodes: { min: 1, max: 100, step: 1 },
  minutes: { min: 0, max: 180, step: 5 },
} as const;

export interface BrowseFilters {
  /** The words searched for. */
  text: string;
  /** Only titles that are these very words. The setting `search.exact` has the say while it is not said. */
  exact: boolean | null;
  genres: readonly string[];
  tags: readonly string[];
  year: number | null;
  season: string | null;
  formats: readonly string[];
  statuses: readonly string[];
  sources: readonly string[];
  country: Country | null;
  score: Range;
  episodes: Range;
  minutes: Range;
  /** With its name, so that nobody has to be asked for it. */
  studio: StudioRef | null;
  onDisk: boolean;
  /** On one of the user's lists, or on none. */
  onList: boolean | null;
  /** Nothing for what fits the words best, or without words for what is trending. */
  sort: Sort | null;
}

export const NO_FILTERS: BrowseFilters = {
  text: '',
  exact: null,
  genres: [],
  tags: [],
  year: null,
  season: null,
  formats: [],
  statuses: [],
  sources: [],
  country: null,
  score: ANY,
  episodes: ANY,
  minutes: ANY,
  studio: null,
  onDisk: false,
  onList: null,
  sort: null,
};

const YES_NO: Record<string, boolean> = { yes: true, no: false };
const yesNo = (value: string | null) => (value === null ? null : (YES_NO[value] ?? null));
const sayYesNo = (value: boolean | null) => (value === null ? null : value ? 'yes' : 'no');

const number = (value: string | undefined) => (value && /^\d{1,4}$/.test(value) ? Number(value) : null);

function range(value: string | null): Range {
  const ends = /^(\d*)-(\d*)$/.exec(value ?? '');
  return ends ? [number(ends[1]), number(ends[2])] : ANY;
}
const sayRange = ([from, to]: Range) => (from === null && to === null ? null : `${from ?? ''}-${to ?? ''}`);

function studio(value: string | null): StudioRef | null {
  const parts = /^(\d+)-(.+)$/.exec(value ?? '');
  return parts && { id: Number(parts[1]), name: parts[2]! };
}

export function readFilters(address: URLSearchParams): BrowseFilters {
  const all = (name: string) => [...new Set(address.getAll(name).filter(Boolean))];
  // AniList refuses the whole question for one word it does not have.
  const known = (name: string, words: object) => all(name).filter((one) => Object.hasOwn(words, one));
  const sort = SORTS.find((one) => one === address.get('sort'));
  return {
    text: address.get('q')?.trim() ?? '',
    exact: yesNo(address.get('exact')),
    genres: all('genre'),
    tags: all('tag'),
    year: number(address.get('year') ?? undefined),
    season: known('season', SEASONS)[0] ?? null,
    formats: known('format', FORMATS),
    statuses: known('status', STATUSES),
    sources: known('source', SOURCES),
    country: COUNTRIES.find((one) => one === address.get('country')) ?? null,
    score: range(address.get('score')),
    episodes: range(address.get('episodes')),
    minutes: range(address.get('minutes')),
    studio: studio(address.get('studio')),
    onDisk: address.get('disk') === 'yes',
    onList: yesNo(address.get('list')),
    sort: sort ?? null,
  };
}

/** What filters nothing is left out. */
export function writeFilters(filters: BrowseFilters): URLSearchParams {
  const address = new URLSearchParams();
  const say = (name: string, value: string | number | null | undefined) => {
    if (value !== null && value !== undefined && value !== '') address.append(name, String(value));
  };
  say('q', filters.text);
  say('exact', filters.text && sayYesNo(filters.exact));
  for (const genre of filters.genres) say('genre', genre);
  for (const tag of filters.tags) say('tag', tag);
  say('year', filters.year);
  say('season', filters.season);
  for (const format of filters.formats) say('format', format);
  for (const status of filters.statuses) say('status', status);
  for (const source of filters.sources) say('source', source);
  say('country', filters.country);
  say('score', sayRange(filters.score));
  say('episodes', sayRange(filters.episodes));
  say('minutes', sayRange(filters.minutes));
  say('studio', filters.studio && `${filters.studio.id}-${filters.studio.name}`);
  say('disk', filters.onDisk ? 'yes' : null);
  say('list', sayYesNo(filters.onList));
  say('sort', filters.sort);
  return address;
}

/** The address of Browse with some filters set. */
export function browsePath(filters: Partial<BrowseFilters> = {}): { pathname: string; search: string } {
  const search = writeFilters({ ...NO_FILTERS, ...filters }).toString();
  return { pathname: '/browse', search: search && `?${search}` };
}

/** How the host is asked, but for the page. */
export const queryOf = (filters: BrowseFilters): DiscoverQuery => ({
  search: filters.text || null,
  genres: [...filters.genres],
  tags: [...filters.tags],
  year: filters.year,
  season: filters.season,
  formats: [...filters.formats],
  statuses: [...filters.statuses],
  sources: [...filters.sources],
  country: filters.country,
  score_from: filters.score[0],
  score_to: filters.score[1],
  episodes_from: filters.episodes[0],
  episodes_to: filters.episodes[1],
  minutes_from: filters.minutes[0],
  minutes_to: filters.minutes[1],
  studio: filters.studio?.id ?? null,
  on_disk: filters.onDisk,
  in_list: filters.onList,
  sort: filters.sort,
});
