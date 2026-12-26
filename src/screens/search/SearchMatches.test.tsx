// SPDX-License-Identifier: GPL-3.0-or-later
// What AniList adds to the results, and what was searched before.
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { matchFixture } from '../../api/mocks/catalog';
import { scenario } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

const cards = async () => within(await screen.findByRole('list', { name: 'Results' })).getAllByRole('button');

it('shows the results at once, and adds what AniList has of them', async () => {
  let answer: () => void = () => {};
  installMocks({
    catalog_match_results: ({ results }) =>
      new Promise((resolve) => (answer = () => resolve(matchFixture(results as never)))),
  });
  openApp('/search?q=lantern');

  expect(await cards()).toHaveLength(3);
  expect(screen.queryByText('TV · 2026 · 4 ep')).toBeNull();
  await act(async () => answer());

  expect(await screen.findAllByText('TV · 2026 · 4 ep')).toHaveLength(2);
  expect(screen.getAllByRole('img', { name: /Lantern/ })).toHaveLength(2);
  await expectAccessible();
});

it('marks a guess, leaves out what is hidden, and confirms a guess before it is opened', async () => {
  const { answers } = scenario(['guessed']);
  const opened = vi.fn(() => ({ anilist: 4 }));
  installMocks({ ...answers, catalog_open_result: opened });
  const user = userEvent.setup();
  const router = openApp('/search?q=harbour');

  const guess = await screen.findByRole('button', { name: 'Harbour Lights' });
  expect(within(guess).getByText('Check match')).toBeTruthy();
  expect(screen.queryByRole('button', { name: /After Dark/ })).toBeNull();
  expect(screen.getByText('4 results')).toBeTruthy();
  await user.click(guess);

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/4'));
  expect(opened).toHaveBeenCalledWith({
    result: expect.objectContaining({ title: 'Harbor Lights', local_id: 8 }),
    guess: { anilist_id: 4, confidence: 0.8, tentative: true },
  });
});

it('asks again until every result has been looked up, and no more often than that takes', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { answers } = scenario(['stale']);
  const asked = vi.fn(answers.catalog_match_results);
  installMocks({ catalog_match_results: asked });
  openApp('/search?q=lantern');
  await cards();

  await act(() => vi.advanceTimersByTimeAsync(10_000));

  // One call for the three titles, and one more.
  expect(asked).toHaveBeenCalledTimes(2);
  expect(await cards()).toHaveLength(3);
});

it('lists what was searched before, and forgets one or all of it', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/search');
  const list = () => screen.getByRole('region', { name: 'Recent searches' });
  await screen.findByRole('region', { name: 'Recent searches' });
  await expectAccessible();
  expect(within(list()).getAllByRole('link')).toHaveLength(2);

  await user.click(screen.getByRole('button', { name: 'Remove “lantern” from recent searches' }));
  await waitFor(() => expect(within(list()).getAllByRole('link')).toHaveLength(1));

  await user.click(screen.getByRole('button', { name: 'Clear all' }));
  await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Clear searches' }));
  expect(await screen.findByText('Type a title in the search field to find a show.')).toBeTruthy();
});

it('offers what was searched before under the search field', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await user.click(screen.getByRole('combobox', { name: 'Search' }));
  await user.click(await screen.findByRole('option', { name: 'paper harbour' }));

  await screen.findByRole('heading', { level: 1, name: 'Results for “paper harbour”' });
  expect(router.state.location.pathname).toBe('/search');
});

it('takes a suggestion with the keyboard', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await user.click(screen.getByRole('combobox', { name: 'Search' }));
  await screen.findByRole('listbox');
  await user.keyboard('{ArrowDown}{Enter}');

  await screen.findByRole('heading', { level: 1, name: 'Results for “lantern”' });
});

const recentLinks = async () =>
  within(await screen.findByRole('region', { name: 'Recent searches' }))
    .getAllByRole('link')
    .map((link) => link.textContent);

const clearAll = async (user: ReturnType<typeof userEvent.setup>) => {
  await user.click(await screen.findByRole('button', { name: 'Clear all' }));
  await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Clear searches' }));
  await screen.findByText('Type a title in the search field to find a show.');
};

it('keeps a search when the user makes it, not when its results are fetched again', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/search');

  await user.type(await screen.findByRole('combobox', { name: 'Search' }), 'frieren{Enter}');
  await cards();
  await act(() => router.navigate('/search'));
  await waitFor(async () => expect((await recentLinks())[0]).toBe('frieren'));
  await clearAll(user);

  // Back to the results, which are fetched again, and on to the empty search.
  await act(() => router.navigate(-1));
  await cards();
  await act(() => router.navigate('/search'));

  expect(await screen.findByText('Type a title in the search field to find a show.')).toBeTruthy();
  expect(screen.queryByRole('region', { name: 'Recent searches' })).toBeNull();
});

it('keeps a search picked from the recent ones as the newest', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/search');
  await waitFor(async () => expect(await recentLinks()).toEqual(['lantern', 'paper harbour']));

  await user.click(screen.getByRole('link', { name: 'paper harbour' }));
  await cards();
  await act(() => router.navigate('/search'));

  await waitFor(async () => expect(await recentLinks()).toEqual(['paper harbour', 'lantern']));
});

it('lets the same search picked again take its own place in the history', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  const field = screen.getByRole('combobox', { name: 'Search' });
  await user.type(field, 'lantern{Enter}');
  await screen.findByRole('heading', { level: 1, name: 'Results for “lantern”' });
  await user.click(field);
  await user.click(await screen.findByRole('option', { name: 'lantern' }));
  await act(() => router.navigate(-1));

  expect(await screen.findByRole('heading', { level: 1, name: 'History' })).toBeTruthy();
});
