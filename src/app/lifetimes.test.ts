// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { untilListsAreOld } from './lifetimes';

const MINUTE = 60_000;
const NOW = Date.UTC(2026, 11, 30, 12);
const list = (minutesOld: number | null, stale = false) => ({
  shows: [],
  fetched_at: minutesOld === null ? null : (NOW - minutesOld * MINUTE) / 1000,
  stale,
});
const left = (trending: ReturnType<typeof list>, season: ReturnType<typeof list>) =>
  untilListsAreOld({ state: { data: { trending, season }, dataUpdatedAt: NOW } }) / MINUTE;

it('keeps the lists of Home until the first of them is old for the host', () => {
  expect(left(list(10), list(10))).toBe(50);
  expect(left(list(10), list(350))).toBe(10);
});

it('keeps no list that is old or was never fetched', () => {
  expect(left(list(10), list(400, true))).toBe(0);
  expect(left(list(null), list(10))).toBe(0);
  expect(untilListsAreOld({ state: { dataUpdatedAt: 0 } })).toBe(0);
});
