// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import { errorText } from './errorText';

it('fills the params of a code into its text', () => {
  expect(errorText({ code: 'engine.http_status', params: { status: 503 } })).toEqual({
    title: 'The source answered with an error',
    body: 'The source answered with an error (503).',
  });
});

it('picks the plural form by count', () => {
  const body = (count: number) => errorText({ code: 'downloads.batch_too_large', params: { count } }).body;

  expect(body(1)).toBe('Confirmation needed for 1 episode.');
  expect(body(40)).toBe('Confirmation needed for 40 episodes.');
});

it('has a text of its own for a reason that has one', () => {
  const body = (reason: string) => errorText({ code: 'setup.extract_failed', params: { tool: 'ffmpeg', reason } }).body;

  expect(body('archive')).toBe('Could not unpack ffmpeg.');
  expect(body('disk_full')).toBe('There is not enough free space to unpack ffmpeg. Free some and try again.');
});

it('falls back to the text of the module, then of the app, and shows the code', () => {
  expect(errorText({ code: 'engine.brand_new' })).toEqual({
    title: 'Engine problem',
    body: 'Something went wrong while looking for streams.',
    code: 'engine.brand_new',
  });
  expect(errorText({ code: 'unheard.of' })).toEqual({
    title: 'Problem',
    body: 'Something went wrong inside Moonreel.',
    code: 'unheard.of',
  });
});
