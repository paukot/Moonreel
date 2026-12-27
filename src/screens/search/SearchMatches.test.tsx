// SPDX-License-Identifier: GPL-3.0-or-later
// What AniList adds to the results, and what was searched before.
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { MatchedResults } from '../../api/bindings/MatchedResults';
import type { SourceShow } from '../../api/bindings/SourceShow';
import { installMocks } from '../../api/mocks';
import { matchFixture } from '../../api/mocks/catalog';
import { searchFixture } from '../../api/mocks/engine';
import { scenario } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { facts } from '../../test/facts';

afterEach(() => clearMocks());

const cards = async () => within(await screen.findByRole('list', { name: 'Results' })).getAllByRole('button');

it('shows the results at once, and adds what AniList has of them', async () => {
  let answer: () => void = () => {};
  installMocks({
    catalog_match_results: ({ results }) =>
      new Promise((resolve) => (answer = () => resolve(matchFixture(results as never)))),
  });
  openApp('/search?q=lantern');

  expect(await cards()).toHaveLength(3);
  expect(screen.queryByText(facts('TV 2026 4 ep'))).toBeNull();
  await act(async () => answer());

  expect(await screen.findAllByText(facts('TV 2026 4 ep'))).toHaveLength(2);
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
  expect(screen.getByRole('button', { name: 'Check match: Harbour Lights' })).toBeTruthy();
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

/** AniList gets to the first of the three results only. */
const partly = (results: SourceShow[]): MatchedResults => ({
  complete: false,
  retry_after_s: null,
  results: matchFixture(results).results.map((matched, at) =>
    at === 0 ? matched : { ...matched, outcome: 'unmatched' as const, anilist_id: null, show: null },
  ),
});

it('asks as often on each visit, and keeps what an earlier answer said', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  let calls = 0;
  const asked = vi.fn(({ results }: Record<string, unknown>) =>
    ++calls === 1 ? matchFixture(results as SourceShow[]) : partly(results as SourceShow[]),
  );
  installMocks({ catalog_match_results: asked });
  const router = openApp('/search?q=lantern');
  expect(await screen.findAllByText(facts('TV 2026 4 ep'))).toHaveLength(2);

  await act(() => router.navigate('/history'));
  await screen.findByRole('heading', { level: 1, name: 'History' });
  await act(() => router.navigate(-1));
  await cards();
  await act(() => vi.advanceTimersByTimeAsync(10_000));

  // Once on the first visit, and on the second once and once more.
  expect(asked).toHaveBeenCalledTimes(3);
  expect(screen.getAllByText(facts('TV 2026 4 ep'))).toHaveLength(2);
});

it('asks about a result anew when the source has learnt which show it is', async () => {
  const { answers } = scenario(['guessed']);
  let searches = 0;
  installMocks({
    ...answers,
    engine_search: () => {
      const found = answers.engine_search({}) as SourceShow[];
      // The second time the source knows the show that was guessed.
      return ++searches === 1
        ? found
        : found.map((show) => (show.local_id === 8 ? { ...show, anilist_id: 99, local_id: null } : show));
    },
  });
  const router = openApp('/search?q=harbour');
  await screen.findByRole('button', { name: 'Harbour Lights' });

  await act(() => router.navigate('/history'));
  await screen.findByRole('heading', { level: 1, name: 'History' });
  await act(() => router.navigate(-1));

  expect(await screen.findByRole('button', { name: 'Harbor Lights' })).toBeTruthy();
  expect(screen.queryByText('Check match')).toBeNull();
});

it('waits out a pause of AniList before it asks again, a few times at most', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const asked = vi.fn(({ results }: Record<string, unknown>) => ({
    ...partly(results as SourceShow[]),
    retry_after_s: 60,
  }));
  installMocks({ catalog_match_results: asked });
  openApp('/search?q=lantern');
  await cards();

  await act(() => vi.advanceTimersByTimeAsync(50_000));
  expect(asked).toHaveBeenCalledTimes(1);
  await act(() => vi.advanceTimersByTimeAsync(20_000));
  expect(asked).toHaveBeenCalledTimes(2);
  await act(() => vi.advanceTimersByTimeAsync(600_000));
  expect(asked).toHaveBeenCalledTimes(4);
});

const remove = (query: string) => screen.getByRole('button', { name: `Remove “${query}” from recent searches` });
const heading = () => screen.getByRole('heading', { level: 1, name: 'Search' });

it('lists what was searched before, and forgets one or all of it', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/search');
  const list = () => screen.getByRole('region', { name: 'Recent searches' });
  await screen.findByRole('region', { name: 'Recent searches' });
  await expectAccessible();
  expect(within(list()).getAllByRole('link')).toHaveLength(2);

  await user.click(remove('lantern'));
  await waitFor(() => expect(within(list()).getAllByRole('link')).toHaveLength(1));
  // The focus goes to what is now in the place of the button.
  await waitFor(() => expect(document.activeElement).toBe(remove('paper harbour')));

  await user.click(screen.getByRole('button', { name: 'Clear all' }));
  await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Clear searches' }));
  expect(await screen.findByText('Type a title in the search field to find a show.')).toBeTruthy();
  await waitFor(() => expect(document.activeElement).toBe(heading()));
});

it('takes the focus to the heading when the last recent search is removed', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/search');
  await screen.findByRole('region', { name: 'Recent searches' });

  await user.click(remove('paper harbour'));
  await waitFor(() => expect(document.activeElement).toBe(remove('lantern')));
  await user.keyboard('{Enter}');

  await waitFor(() => expect(document.activeElement).toBe(heading()));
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

/** A guess that is being confirmed: the host answers when told to. */
async function confirming() {
  let answer = () => {};
  const opened = vi.fn(
    () =>
      new Promise((resolve) => {
        answer = () => resolve({ anilist: 4 });
      }),
  );
  installMocks({ ...scenario(['guessed']).answers, catalog_open_result: opened });
  const user = userEvent.setup();
  const router = openApp('/search?q=harbour');
  const guess = await screen.findByRole('button', { name: 'Harbour Lights' });
  return { user, router, guess, opened, answer: () => act(async () => answer()) };
}

it('opens a guessed result once, however often it is clicked', async () => {
  const { user, router, guess, opened, answer } = await confirming();

  await user.click(guess);
  await user.click(guess);
  await answer();
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/4'));

  expect(opened).toHaveBeenCalledTimes(1);
  await act(() => router.navigate(-1));
  expect(router.state.location.pathname).toBe('/search');
});

it('moves nobody who has gone elsewhere while a guess is confirmed', async () => {
  const { user, router, guess, answer } = await confirming();

  await user.click(guess);
  await act(() => router.navigate('/history'));
  await screen.findByRole('heading', { level: 1, name: 'History' });
  await answer();

  expect(router.state.location.pathname).toBe('/history');
});

it('counts the tries anew when a list comes back on the same screen', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const asked = vi.fn(({ results }: Record<string, unknown>) => partly(results as SourceShow[]));
  // Each query has a list of its own.
  installMocks({
    catalog_match_results: asked,
    engine_search: ({ query }) => searchFixture.map((show) => ({ ...show, title: `${show.title} (${String(query)})` })),
  });
  const router = openApp('/search?q=lantern');
  const visit = async (go: () => void | Promise<void>) => {
    await act(go);
    await cards();
    await act(() => vi.advanceTimersByTimeAsync(10_000));
  };
  await visit(() => {});
  await visit(() => router.navigate('/search?q=other'));
  await visit(() => router.navigate(-1));

  // Twice for each of the three visits.
  expect(asked).toHaveBeenCalledTimes(6);
});
