// SPDX-License-Identifier: GPL-3.0-or-later
import { afterEach, expect, it, vi } from 'vitest';
import { arrange, type Named, type Sort } from './arrange';

afterEach(() => vi.restoreAllMocks());

interface About {
  watched?: number;
  added?: number;
  score?: number;
  progress?: number;
}

const entry = (title: string, { watched, added = 0, score, progress = 0 }: About = {}) =>
  ({
    title,
    show: { anilist_id: 0, title, info: { episodes_total: 20 } },
    entry: { score: score ?? null, progress },
    added_at: added,
    last_watched_at: watched ?? null,
  }) as unknown as Named;

// No two orders of these are the same, and none is the order they come in.
const ENTRIES = [
  entry('Dune', { watched: 20, added: 3, score: 90, progress: 15 }),
  entry('Amber', { added: 2, score: 50, progress: 18 }),
  entry('Cedar', { watched: 30, added: 1, score: 70, progress: 5 }),
  entry('Birch', { watched: 10, added: 4, progress: 10 }),
];

const titles = (sort: Sort, filter = '') => arrange(ENTRIES, sort, filter, 'en').map((item) => item.title);

it.each<[Sort, string[]]>([
  ['title', ['Amber', 'Birch', 'Cedar', 'Dune']],
  ['watched', ['Cedar', 'Dune', 'Birch', 'Amber']],
  ['added', ['Birch', 'Dune', 'Amber', 'Cedar']],
  ['score', ['Dune', 'Cedar', 'Amber', 'Birch']],
  ['progress', ['Amber', 'Dune', 'Birch', 'Cedar']],
])('orders by %s, with what has no value last', (sort, expected) => {
  expect(titles(sort)).toEqual(expected);
});

it('finds a title without regard to case also where I is lowered as in Turkish', () => {
  // What a WebKit view does on a system set to Turkish, which the engine of a test does not.
  const lower = String.prototype.toLocaleLowerCase;
  vi.spyOn(String.prototype, 'toLocaleLowerCase').mockImplementation(function (this: string) {
    return lower.call(this, 'tr');
  });

  expect(arrange([entry('Initial D')], 'title', 'initial', 'en')).toHaveLength(1);
});
