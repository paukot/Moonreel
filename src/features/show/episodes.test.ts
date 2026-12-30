// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { showInfoFixture } from '../../api/mocks/catalog';
import { airedCount, allEpisodes } from './episodes';

const show = (some: object) => ({ ...showInfoFixture(1, 'A show'), ...some });

it('counts the episodes that are out, and none that is still to come', () => {
  expect(airedCount(show({ status: 'FINISHED', episodes_total: 12 }))).toBe(12);
  expect(airedCount(show({ status: 'RELEASING', episodes_total: 12, next_airing_episode: 5 }))).toBe(4);
  expect(airedCount(show({ status: 'RELEASING', episodes_total: 12, next_airing_episode: null }))).toBe(0);
  expect(airedCount(show({ status: 'NOT_YET_RELEASED', episodes_total: 12 }))).toBe(0);
  expect(airedCount(show({ status: 'FINISHED', episodes_total: null }))).toBe(0);
});

it('puts what is on this computer among them by its number', () => {
  const info = show({ status: 'FINISHED', episodes_total: 3 });
  expect(allEpisodes(['0', '2', '2.5', '4'], info)).toEqual(['0', '1', '2', '2.5', '3', '4']);
  expect(allEpisodes(['2', 'S1'], info)).toEqual(['1', '2', '3', 'S1']);
  expect(allEpisodes(['2', '1'], null)).toEqual(['2', '1']);
});

it('is not led by a number that no show has', () => {
  expect(allEpisodes([], show({ status: 'FINISHED', episodes_total: 4_000_000_000 }))).toHaveLength(10_000);
});
