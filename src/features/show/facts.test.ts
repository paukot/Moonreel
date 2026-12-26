// SPDX-License-Identifier: GPL-3.0-or-later
import i18next from 'i18next';
import { beforeAll, expect, it } from 'vitest';
import { showInfoFixture } from '../../api/mocks/catalog';
import { startsOn } from './facts';

beforeAll(() => i18next.loadNamespaces('show'));

it.each([
  ['2027-01-05', 'Starts on January 5, 2027'],
  ['2027-01', 'Starts in January 2027'],
  ['2027', 'Starts in 2027'],
  [null, 'Not yet aired'],
])('says when a show that starts %s does', (start_date, text) => {
  expect(startsOn({ ...showInfoFixture(3, 'x'), start_date })).toBe(text);
});
