// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import type { CatalogEpisode } from '../../api/bindings/CatalogEpisode';
import { nextUp } from './nextUp';

const EPISODES = ['1', '2', '2.5', '3'];
const watched = (episode: string): CatalogEpisode => ({
  episode,
  position: 90,
  duration: 90,
  watched: true,
  resume_at: null,
});
const stopped = (episode: string): CatalogEpisode => ({
  episode,
  position: 40,
  duration: 90,
  watched: false,
  resume_at: 40,
});

it.each([
  ['a show not begun', [], { kind: 'play', episode: '1' }],
  ['one stopped in the middle', [stopped('2'), watched('1')], { kind: 'continue', episode: '2' }],
  ['one watched up to an episode', [watched('2'), watched('1')], { kind: 'continue', episode: '2.5' }],
  // Played last decides, not the furthest.
  ['an early one taken up again', [stopped('1'), watched('2.5')], { kind: 'continue', episode: '1' }],
  ['one with a gap left behind', [watched('3'), watched('1')], { kind: 'continue', episode: '2' }],
  ['one watched to the end', EPISODES.map(watched), { kind: 'again', episode: '1' }],
  ['one whose episode left the source', [stopped('9'), watched('1')], { kind: 'continue', episode: '2' }],
])('knows what comes next for %s', (_, saved, next) => {
  expect(nextUp(EPISODES, saved)).toEqual(next);
});

it('has nothing for a show without episodes', () => {
  expect(nextUp([], [watched('1')])).toBeUndefined();
});
