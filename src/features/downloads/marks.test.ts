// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { downloadedFileFixture, downloadFixture } from '../../api/mocks/downloads';
import { episodesHere, marksOf } from './marks';

it('marks what is here, what is being fetched and what waits', () => {
  const jobs = [
    downloadFixture(1, { episode: '1', state: 'downloading' }),
    downloadFixture(2, { episode: '2', state: 'paused' }),
    downloadFixture(3, { episode: '3', state: 'failed' }),
    downloadFixture(4, { episode: '4', state: 'queued', mode: 'dub' }),
    downloadFixture(5, { episode: '10', state: 'finishing' }),
  ];
  const files = [
    downloadedFileFixture(1, { episode: '1' }),
    downloadedFileFixture(6, { episode: '6', incomplete: { found_s: 1, expected_s: 2 } }),
    downloadedFileFixture(7, { episode: '7', missing: true }),
  ];

  const marks = marksOf(jobs, files, 'sub');

  expect(marks).toEqual({ '1': 'downloaded', '2': 'queued', '6': 'incomplete', '10': 'downloading' });
  expect(episodesHere(marks)).toEqual(['1', '6']);
});
