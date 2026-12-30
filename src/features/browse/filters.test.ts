// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { FORMATS, SEASONS, SOURCES, STATUSES } from '../show/facts';
import {
  browsePath,
  COUNTRIES,
  NO_FILTERS,
  queryOf,
  readFilters,
  SORTS,
  writeFilters,
  type BrowseFilters,
} from './filters';

const again = (filters: BrowseFilters) => readFilters(new URLSearchParams(writeFilters(filters).toString()));

/** Each filter with values that must come back, the ends of its scale and odd words among them. */
const VALUES: { [F in keyof BrowseFilters]: BrowseFilters[F][] } = {
  text: ['', 'sea & sky', '灯台守', '100% +1 #2?'],
  exact: [null, true, false],
  genres: [[], ['Drama'], ['Slice of Life', 'Sci-Fi']],
  tags: [[], ['Found Family', "Boys' Love", 'CGI & 3D']],
  year: [null, 1963, 2026],
  season: [null, ...Object.keys(SEASONS)],
  formats: [[], Object.keys(FORMATS)],
  statuses: [[], Object.keys(STATUSES)],
  sources: [[], Object.keys(SOURCES)],
  country: [null, ...COUNTRIES],
  score: [
    [null, null],
    [60, null],
    [null, 90],
    [0, 100],
  ],
  episodes: [
    [null, null],
    [12, null],
    [null, 26],
    [12, 12],
  ],
  minutes: [
    [null, null],
    [20, 30],
  ],
  studio: [null, { id: 44, name: 'A-1 Pictures & Co.' }],
  onDisk: [false, true],
  onList: [null, true, false],
  sort: [null, ...SORTS],
};

it.each(Object.entries(VALUES))('finds %s in the address as it was set', (name, values) => {
  for (const value of values) {
    // Whether the words are exact is only said of words.
    const filters: BrowseFilters = { ...NO_FILTERS, ...(name === 'exact' && { text: 'tide' }), [name]: value };
    expect(again(filters)).toEqual(filters);
  }
});

it('finds all of them at once', () => {
  const last = Object.entries(VALUES).map(([name, values]) => [name, values.at(-1)]);
  const filters = Object.fromEntries(last) as BrowseFilters;

  expect(again(filters)).toEqual(filters);
});

it('says nothing of what is not set', () => {
  expect(browsePath()).toEqual({ pathname: '/browse', search: '' });
  expect(browsePath({ year: 2026, season: 'WINTER' }).search).toBe('?year=2026&season=WINTER');
});

it('leaves out of an address what AniList would refuse', () => {
  const written =
    'year=soon&season=RAIN&format=TV&format=REEL&status=x&source=x&country=XX&score=high&sort=luck&list=x';

  expect(readFilters(new URLSearchParams(written))).toEqual({ ...NO_FILTERS, formats: ['TV'] });
});

it('asks the host for every filter there is', () => {
  const none = queryOf(NO_FILTERS);
  const asked = Object.entries(VALUES).map(([name, values]) => queryOf({ ...NO_FILTERS, [name]: values.at(-1) }));
  const reached = new Set(
    asked.flatMap((query) =>
      Object.entries(query).flatMap(([key, value]) =>
        JSON.stringify(value) === JSON.stringify(none[key as keyof typeof none]) ? [] : key,
      ),
    ),
  );

  // What is an exact title is found out here.
  expect([...reached].sort()).toEqual(Object.keys(none).sort());
});
