// SPDX-License-Identifier: GPL-3.0-or-later
import { renderHook } from '@testing-library/react';
import { expect, it } from 'vitest';
import { FACES, nearest, primaryOf, STARS, useScoreText, type Scale } from './score';
import { accountFixture } from '../../api/mocks/trackers';

it.each<[Scale, number, string, string]>([
  ['hundred', 85, '85', '85 out of 100'],
  ['ten_decimal', 85, '8.5', '8.5 out of 10'],
  ['ten', 85, '9', '9 out of 10'],
  ['half_steps', 85, '8.5', '8.5 out of 10'],
  ['stars', 70, '4/5', '4 stars of 5'],
  ['stars', 10, '1/5', '1 star of 5'],
  ['faces', 60, 'Fine', 'Fine'],
])('writes a score as an account does that counts in %s', (scale, score, short, full) => {
  const { result } = renderHook(() => useScoreText(scale));
  expect(result.current(score)).toEqual({ short, full });
});

it('takes the choice a score is next to, the higher one midway', () => {
  expect([1, 20, 49, 60, 100].map((score) => nearest(score, STARS))).toEqual([0, 1, 2, 3, 4]);
  expect([1, 47, 48, 100].map((score) => nearest(score, FACES))).toEqual([0, 0, 1, 2]);
});

it('goes by the chosen account, else by the one there is', () => {
  const mal = accountFixture('mal');
  const anilist = accountFixture('anilist');
  expect(primaryOf([anilist, mal], 'mal')).toBe(mal);
  expect(primaryOf([mal], 'anilist')).toBe(mal);
  expect(primaryOf([], 'anilist')).toBeUndefined();
});
