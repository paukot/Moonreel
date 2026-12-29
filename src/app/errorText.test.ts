// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { errorText } from './errorText';

it('fills the params of a code into its text', () => {
  expect(errorText({ code: 'catalog.rate_limited', params: { seconds: 30 } })).toEqual({
    title: 'Slowing down',
    body: 'AniList asked Moonreel to slow down. Trying again in 30 s.',
  });
});

it('has a text of its own for a reason that has one', () => {
  const body = (reason: string) => errorText({ code: 'updates.app_install_failed', params: { reason } }).body;

  expect(body('unheard_of')).toBe('The update could not be installed.');
  expect(body('download')).toBe('The new version could not be downloaded.');
});

it('falls back to the text of the module, then of the app, and shows the code', () => {
  expect(errorText({ code: 'catalog.brand_new' })).toEqual({
    title: 'Listing problem',
    body: 'Something went wrong with the listings.',
    code: 'catalog.brand_new',
  });
  expect(errorText({ code: 'unheard.of' })).toEqual({
    title: 'Problem',
    body: 'Something went wrong inside Moonreel.',
    code: 'unheard.of',
  });
});
