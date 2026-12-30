// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { installMocks, type Answers } from '../../api/mocks';
import { showCardFixture } from '../../api/mocks/rows';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

/** A Wednesday, at noon. */
const NOW = new Date(2026, 8, 30, 12);
const WIDE = { width: 1800, height: 900 };

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(NOW);
});
afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

function open(more: Answers = {}, room?: { width: number; height: number }, name?: ScenarioName) {
  const { answers, pictures } = scenario(name ? [name] : []);
  installMocks({ ...answers, ...more }, {}, pictures);
  return openApp('/schedule', room);
}

const airing = (id: number, at: Date, more: Partial<ShowCard> = {}) =>
  showCardFixture(id, { status: null, availability: null, airing: { episode: 4, at: at.getTime() / 1000 }, ...more });
const answer = (...shows: ShowCard[]): Answers => ({
  catalog_schedule: () => ({ shows, fetched_at: 0, stale: false }),
});
const day = (name: RegExp) => screen.findByRole('region', { name });

it('has a column for each day of the week where there is room', async () => {
  const asked = vi.fn((_: Record<string, unknown>) => ({ shows: [], fetched_at: 0, stale: false }));
  open({ catalog_schedule: asked }, WIDE);

  await waitFor(() =>
    expect(screen.getAllByRole('region', { name: /^(Mon|Tue|Wed|Thu|Fri|Sat|Sun)/ })).toHaveLength(7),
  );
  expect(screen.queryByRole('tablist')).toBeNull();
  expect(screen.getByText(/September 28\s–\sOctober 4, 2026/)).toBeTruthy();
  expect(within(await day(/^Wed/)).getByText('Today')).toBeTruthy();
  expect(asked.mock.calls[0]![0]).toEqual({
    from: new Date(2026, 8, 28).getTime() / 1000,
    to: new Date(2026, 9, 5).getTime() / 1000,
  });
  await expectAccessible();
});

it('begins with today where there is room for one day, and leads to the others by tabs', async () => {
  open(answer(airing(2, new Date(2026, 8, 30, 15)), airing(5, new Date(2026, 9, 1, 9, 30))));
  const user = userEvent.setup();

  const today = await day(/^Wednesday/);
  expect((await within(today).findByRole('button')).textContent).toMatch(/3:00\sPMin 3 hours.*Episode 4$/);
  await expectAccessible();

  await user.click(screen.getByRole('tab', { name: 'Thu' }));
  const entry = within(await day(/^Thursday/)).getByRole('button');
  expect(entry.textContent).toMatch(/9:30\sAM/);
  // It counts down only what airs today.
  expect(entry.textContent).not.toContain('in ');
});

it('marks what is on a list or on this computer, and can show those alone', async () => {
  const at = new Date(2026, 8, 30, 15);
  open(answer(airing(2, at, { status: 'watching' }), airing(5, at, { availability: undefined }), airing(3, at)));
  const user = userEvent.setup();
  const today = await day(/^Wednesday/);
  await waitFor(() => expect(within(today).getAllByRole('button')).toHaveLength(3));
  expect(within(today).getByText('In My List: Watching')).toBeTruthy();

  await user.click(screen.getByRole('switch', { name: 'My shows only' }));

  expect(within(today).getAllByRole('button')).toHaveLength(1);
  await user.click(screen.getByRole('tab', { name: 'Fri' }));
  expect(await screen.findByText('Nothing of yours airs.')).toBeTruthy();
});

it('goes to the week before and after, and back to this one', async () => {
  open();
  const user = userEvent.setup();
  expect(screen.queryByRole('button', { name: 'This week' })).toBeNull();

  await user.click(await screen.findByRole('button', { name: 'Next week' }));
  expect(await screen.findByText(/October 5\s–\s11, 2026/)).toBeTruthy();
  await user.click(screen.getByRole('button', { name: 'This week' }));

  expect(await screen.findByText(/September 28\s–\sOctober 4, 2026/)).toBeTruthy();
});

it('opens the show of an entry', async () => {
  const router = open(answer(airing(2, new Date(2026, 8, 30, 15))));
  const user = userEvent.setup();

  await user.click(await within(await day(/^Wednesday/)).findByRole('button'));

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/2'));
});

it('offers to ask again when the week could not be read', async () => {
  const read = unreadable();
  open({ catalog_schedule: read.answer });
  const user = userEvent.setup();

  await screen.findByRole('alert');
  await pressAndFail(user, read);
  await expectAccessible();
});
