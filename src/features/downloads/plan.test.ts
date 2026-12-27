// SPDX-License-Identifier: GPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { downloadedFileFixture, downloadFixture } from '../../api/mocks/downloads';
import { rangeOf } from '../show/range';
import { plan } from './plan';

const list = Array.from({ length: 28 }, (_, at) => String(at + 1));
const watched = new Set(list.slice(0, 7));
const unwatched = list.filter((episode) => !watched.has(episode));
const files = [downloadedFileFixture(8), downloadedFileFixture(9)];
const jobs = [downloadFixture(10), downloadFixture(11, { state: 'failed' })];

const counts = (chosen: string[], mode: 'sub' | 'dub' = 'sub', have = files, queued = jobs) => {
  const { add, downloaded, queued: waiting, failed, incomplete } = plan(chosen, mode, have, queued);
  return [add.length, downloaded.length, waiting.length, failed.length, incomplete.length];
};

describe('what the dialog adds', () => {
  it.each([
    ['all unwatched', unwatched, [17, 2, 1, 1, 0]],
    ['all', list, [24, 2, 1, 1, 0]],
    ['one that is there', ['8'], [0, 1, 0, 0, 0]],
    ['a range with watched ones', rangeOf(list, '5', '12').episodes, [4, 2, 1, 1, 0]],
    ['a selection', ['3', '8', '10'], [1, 1, 1, 0, 0]],
  ])('%s', (_, chosen, expected) => {
    expect(counts(chosen)).toEqual(expected);
  });

  it('counts the version that was asked for only', () => {
    expect(counts(unwatched, 'dub')).toEqual([21, 0, 0, 0, 0]);
  });

  it('adds an episode whose file is gone again', () => {
    const gone = [downloadedFileFixture(9, { missing: true })];

    expect(counts(['9'], 'sub', gone, [])).toEqual([1, 0, 0, 0, 0]);
  });

  it('leaves a possibly incomplete one alone and names it', () => {
    const short = [downloadedFileFixture(9, { incomplete: { found_s: 60, expected_s: 1440 } })];

    expect(plan(['9', '12'], 'sub', short, [])).toMatchObject({ add: ['12'], incomplete: ['9'] });
  });

  it('lets an open job speak for a possibly incomplete one, as it is being fetched again', () => {
    const short = [downloadedFileFixture(9, { incomplete: { found_s: 60, expected_s: 1440 } })];

    expect(plan(['9'], 'sub', short, [downloadFixture(9)])).toMatchObject({
      queued: ['9'],
      again: ['9'],
      downloaded: [],
      incomplete: [],
    });
    expect(plan(['9'], 'sub', short, [downloadFixture(9, { state: 'failed' })])).toMatchObject({
      failed: ['9'],
      again: ['9'],
    });
  });

  it('is not held back by a finished job whose file was deleted', () => {
    expect(counts(['5'], 'sub', [], [downloadFixture(5, { state: 'completed' })])).toEqual([1, 0, 0, 0, 0]);
  });
});

describe('a range', () => {
  const numbers = ['1', '2', '2.5', '3'];

  it('goes by the order of the list', () => {
    expect(rangeOf(numbers, ' 2', '3 ').episodes).toEqual(['2', '2.5', '3']);
  });

  it('says what is wrong with it', () => {
    expect(rangeOf(numbers, '3', '1')).toMatchObject({ backwards: true, episodes: [] });
    expect(rangeOf(numbers, '9', '3')).toMatchObject({ fromUnknown: true, toUnknown: false, episodes: [] });
  });
});
