// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import type { CatalogTaste } from '../../api/bindings/CatalogTaste';
import { homeShowFixture } from '../../api/mocks/catalog';
import { arranged, groups } from './arrange';

const taste: CatalogTaste = {
  because: [homeShowFixture(1), homeShowFixture(2)],
  genres: ['Drama'],
  collections: ['Rainy days'],
  trackers: [],
};
const names = (places: ReturnType<typeof arranged>) => places.map(({ row }) => row);

it('keeps the order and the choices of the user, and has a row they do not know after them', () => {
  const places = arranged([
    { row: 'popular', shown: true },
    { row: 'continue', shown: false },
  ]);

  expect(places.slice(0, 3)).toEqual([
    { row: 'popular', shown: true },
    { row: 'continue', shown: false },
    { row: 'up_next', shown: true },
  ]);
  expect(new Set(names(places)).size).toBe(names(arranged([])).length);
  expect(places).toHaveLength(names(arranged([])).length);
});

it('asks first for what the page begins with, whatever the order', () => {
  expect(groups(names(arranged([])), taste)).toEqual({
    first: ['continue', 'season', 'up_next', 'new_on_disk'],
    rest: [
      'top10',
      'airing_today',
      'because:1',
      'because:2',
      'ready_to_start',
      'genre:Drama',
      'franchise_next',
      'popular',
      'upcoming',
      'rewatch',
      'collection:Rainy days',
    ],
  });
  // The billboard needs the two, also where the page does not have them as rows.
  expect(groups(['popular'], undefined)).toEqual({ first: ['continue', 'season', 'popular'], rest: [] });
});

it('has the rows of an account only with one', () => {
  const rows = ['recommended', 'popular', 'favourites_on_disk', 'suggested'] as const;

  expect(groups(rows, { ...taste, trackers: ['mal'] }).rest).toEqual(['popular', 'suggested']);
  expect(groups(rows, { ...taste, trackers: ['anilist'] }).rest).toEqual(rows.slice(0, 3));
  expect(groups(rows, { ...taste, trackers: ['anilist', 'mal'] }).rest).toEqual(rows);
});

it('has the same first group before and after it is known what was watched', () => {
  const rows = ['popular', 'genres', 'top10'] as const;

  expect(groups(rows, undefined).first).toEqual(['continue', 'season', 'popular']);
  expect(groups(rows, taste)).toEqual({ first: ['continue', 'season', 'popular'], rest: ['genre:Drama', 'top10'] });
});
