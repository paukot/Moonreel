// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { exactMatches } from './exactMatches';

const shows = ['Tide', 'Tide  Lines', ' tide lines ', 'Tide Lines 2'].map((title) => ({ title }));

it('takes the whole title, whatever its case and spacing', () => {
  expect(exactMatches('TIDE   LINES', shows, (show) => show.title).map((show) => show.title)).toEqual([
    'Tide  Lines',
    ' tide lines ',
  ]);
});
