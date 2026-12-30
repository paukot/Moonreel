// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { shuffled } from './queue';

it('keeps every episode once, and leaves the list as it was', () => {
  const episodes = ['1', '2', '3', '4', '5'];
  const order = shuffled(episodes);
  expect([...order].sort()).toEqual(episodes);
  expect(episodes).toEqual(['1', '2', '3', '4', '5']);
  expect(shuffled([])).toEqual([]);
});
