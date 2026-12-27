// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { downloadedFileFixture, downloadFixture } from '../../api/mocks/downloads';
import { marksOf } from './marks';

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

  const { marks, incomplete } = marksOf(jobs, files, 'sub');

  expect(marks).toEqual({ '1': 'downloaded', '2': 'queued', '6': 'downloaded', '10': 'downloading' });
  expect(incomplete).toEqual(['6']);
});

it('shows the job that fetches a possibly incomplete episode again, and still says that it is', () => {
  const short = (id: number) =>
    downloadedFileFixture(id, { episode: String(id), incomplete: { found_s: 1, expected_s: 2 } });
  const jobs = [
    downloadFixture(1, { episode: '1', state: 'downloading' }),
    downloadFixture(2, { episode: '2', state: 'failed' }),
  ];

  expect(marksOf(jobs, [short(1), short(2)], 'sub')).toEqual({
    marks: { '1': 'downloading', '2': 'downloaded' },
    incomplete: ['1', '2'],
  });
});
