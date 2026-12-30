// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { statsFixture } from '../../api/mocks/stats';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date(2026, 8, 30, 12, 0));
});

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

function open(path = '/stats', name?: ScenarioName, more: Answers = {}) {
  installMocks({ ...scenario(name ? [name] : []).answers, ...more });
  return openApp(path);
}

const part = (name: string) => screen.findByRole('region', { name });

it('shows the sums of a year, with the largest of each kind first', async () => {
  open();

  const genres = within(await part('Genres')).getAllByRole('meter');
  // The "x" is Base UI's, in a meter.
  expect(genres[0]!.textContent).toBe('Drama147 hrx');
  expect(within(await part('Formats')).getByRole('meter', { name: 'Movie' })).toBeTruthy();
  // The highest score first, as it is given here: of ten.
  const scores = within(await part('Your scores')).getAllByRole('meter');
  expect(scores[0]!.textContent).toBe('102 showsx');
  expect(screen.getByText('Longest: 19')).toBeTruthy();
  expect(within(await part('The last year')).getByText(/Something was watched on 245 days\. Most on/)).toBeTruthy();
  await expectAccessible();
});

it('asks for another time span and keeps it in the address', async () => {
  const asked = vi.fn(({ range }: Record<string, unknown>) => statsFixture(range as 'month'));
  const router = open('/stats', undefined, { stats_overview: asked });
  const user = userEvent.setup();
  await part('Genres');

  await user.click(screen.getByRole('radio', { name: '30 days' }));

  await waitFor(() => expect(asked).toHaveBeenLastCalledWith({ range: 'month' }));
  expect(router.state.location.search).toBe('?range=month');
  expect(await screen.findByText('41 hr, 12 min')).toBeTruthy();
});

it('is counted anew when something was watched', async () => {
  const asked = vi.fn(() => statsFixture());
  open('/stats', undefined, { stats_overview: asked });
  await part('Genres');

  await act(() => emit('moonreel://library/changed', { anilist_id: 1 }));

  await waitFor(() => expect(asked).toHaveBeenCalledTimes(2));
});

it('opens a show of the most watched', async () => {
  const router = open();
  const user = userEvent.setup();
  const rows = within(await part('Most watched')).getAllByRole('button');

  await user.click(rows[0]!);

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/31'));
});

it('leads to the library where nothing was watched yet', async () => {
  const router = open('/stats', 'empty');
  const user = userEvent.setup();

  await user.click(await screen.findByRole('button', { name: 'Open My Library' }));

  await waitFor(() => expect(router.state.location.pathname).toBe('/library'));
});

it('is reached from the history', async () => {
  const router = open('/history');
  const user = userEvent.setup();

  await user.click(await screen.findByRole('button', { name: 'Statistics' }));

  await screen.findByRole('heading', { level: 1, name: 'Statistics' });
  expect(router.state.location.pathname).toBe('/stats');
});

it('keeps the choice of the time span when the sums of one cannot be read', async () => {
  const read = unreadable();
  open('/stats', undefined, {
    stats_overview: ({ range }) => (range === 'month' ? read.answer() : statsFixture(range as 'year')),
  });
  const user = userEvent.setup();
  await part('Genres');

  await user.click(screen.getByRole('radio', { name: '30 days' }));
  await pressAndFail(user, read);
  read.recover(() => statsFixture('month'));
  await user.click(screen.getByRole('button', { name: 'Retry' }));
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 })));

  read.recover(() => Promise.reject({ code: 'storage.io', retryable: true }));
  await user.click(screen.getByRole('radio', { name: 'All time' }));
  expect(await part('Genres')).toBeTruthy();
});
