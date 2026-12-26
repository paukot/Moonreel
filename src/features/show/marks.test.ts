// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { unwatchedBelow } from './marks';

const watched = (...episodes: string[]) =>
  episodes.map((episode) => ({ episode, position: 0, duration: null, watched: true, resume_at: null }));
const list = ['1', '2', '2.5', '3', '4', '5'];

it('names what lies between the progress and the furthest watched episode', () => {
  expect(unwatchedBelow(list, watched('1', '5'), 1)).toEqual(['2', '3', '4']);
  expect(unwatchedBelow(list, watched('1', '3', '5'), 1)).toEqual(['2', '4']);
});

it('leaves what a tracker may have counted, and fractions', () => {
  expect(unwatchedBelow(list, watched('5'), 3)).toEqual(['4']);
  expect(unwatchedBelow(list, watched('1', '2', '2.5'), 2)).toEqual([]);
});

it('has nothing to ask about without a gap', () => {
  expect(unwatchedBelow(list, [], 0)).toEqual([]);
  expect(unwatchedBelow(list, watched('1', '2'), 2)).toEqual([]);
});
