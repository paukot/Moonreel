// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { searchFixture } from '../../api/mocks/engine';
import { scenario } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

afterEach(() => clearMocks());

const open = (query = 'lantern') => openApp(`/search?q=${query}`);
const results = () => screen.findByRole('list', { name: 'Results' });
const cards = async () => within(await results()).getAllByRole('button');

it('shows what the source has, and opens a show by its card', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = open();

  expect(await cards()).toHaveLength(3);
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Results for “lantern”');
  expect(screen.getByText('3 results')).toBeTruthy();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: /Paper Harbour/ }));
  expect(router.state.location.pathname).toBe('/show/local/7');
});

it('narrows to exact matches without asking the source again', async () => {
  const asked = vi.fn(() => searchFixture);
  installMocks({ engine_search: asked });
  const user = userEvent.setup();
  open('the%20%20lantern%20KEEPER');

  expect(await cards()).toHaveLength(3);
  await user.click(screen.getByRole('checkbox', { name: 'Exact match' }));

  expect(await cards()).toHaveLength(1);
  expect(screen.getByText('1 result')).toBeTruthy();
  expect(asked).toHaveBeenCalledTimes(1);
});

it('keeps what was switched for the way back from a show', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = open('the%20lantern%20keeper');
  await cards();

  await user.click(screen.getByRole('checkbox', { name: 'Exact match' }));
  await user.click(screen.getByRole('button', { name: 'The Lantern Keeper' }));
  await screen.findByRole('list', { name: 'Episodes' });
  await act(() => router.navigate(-1));

  expect(await cards()).toHaveLength(1);
  expect(screen.getByRole('checkbox', { name: 'Exact match' }).getAttribute('aria-checked')).toBe('true');
});

it('starts with exact match on when the setting says so, and hints at it when nothing is left', async () => {
  installMocks({ settings_get_all: () => ({ ...settingsFixture, 'search.exact': true }) });
  open();

  expect(await screen.findByText('No results for “lantern”.')).toBeTruthy();
  expect(screen.getByText('Check the spelling, try the Japanese title, or turn off Exact match.')).toBeTruthy();
});

it('says that there is nothing, with ways to get further', async () => {
  const { answers, player } = scenario(['empty']);
  installMocks(answers, player);
  open();

  expect(await screen.findByText('No results for “lantern”.')).toBeTruthy();
  expect(screen.getByText('Check the spelling or try the Japanese title.')).toBeTruthy();
  expect(screen.queryByText(/turn off Exact match/i)).toBeNull();
  await expectAccessible();
});

it('says what failed and tries again when told to', async () => {
  let online = false;
  installMocks({
    engine_search: () => (online ? searchFixture : Promise.reject({ code: 'engine.network', retryable: true })),
  });
  const user = userEvent.setup();
  open();

  expect(await screen.findByText(/Could not reach the source/)).toBeTruthy();
  await expectAccessible();
  online = true;
  await user.click(screen.getByRole('button', { name: 'Retry' }));

  expect(await cards()).toHaveLength(3);
});

it('keeps Retry while the search is asked for again', async () => {
  const read = unreadable();
  installMocks({ engine_search: read.answer });
  const user = userEvent.setup();
  open();

  await screen.findByRole('alert');
  await pressAndFail(user, read);

  // The button goes with the message, and the focus is not to go with them.
  read.recover(() => searchFixture);
  await user.click(screen.getByRole('button', { name: 'Retry' }));
  expect(await cards()).toHaveLength(3);
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 })));
});

it('draws nothing of an earlier failure when that search is asked for again', async () => {
  let asked = 0;
  installMocks({
    engine_search: ({ query }) => {
      if (query === 'second') return searchFixture;
      asked += 1;
      return asked === 1 ? Promise.reject({ code: 'engine.network', retryable: true }) : new Promise(() => {});
    },
  });
  const router = open('first');
  await screen.findByRole('alert');
  await act(() => router.navigate('/search?q=second'));
  await cards();

  await act(() => router.navigate(-1));

  await screen.findByRole('heading', { level: 1, name: 'Results for “first”' });
  await waitFor(() => expect(asked).toBe(2));
  expect(screen.queryByRole('alert')).toBeNull();
  expect(screen.getByRole('main').querySelector('[aria-busy="true"]')).not.toBeNull();
});

it('says that matching is limited in fallback mode', async () => {
  const { engine } = scenario(['limited']);
  installMocks({}, {}, true, engine);
  open();

  expect(await screen.findByText('Limited mode: matching may be less accurate.')).toBeTruthy();
});

it('offers the dub only where the source lists other shows for it', async () => {
  const asked = vi.fn(() => searchFixture);
  const { answers, engine } = scenario(['modes']);
  installMocks({ ...answers, engine_search: asked }, {}, true, engine);
  const user = userEvent.setup();
  open();
  await cards();

  await user.click(screen.getByRole('radio', { name: 'Dub' }));

  await waitFor(() =>
    expect(asked).toHaveBeenLastCalledWith({ query: 'lantern', opts: { mode: 'dub', exact: false } }),
  );
});

it('has no version switch for a source that lists one show for both', async () => {
  installMocks();
  open();
  await cards();

  expect(screen.queryByRole('radio')).toBeNull();
});

it('shows a skeleton, then what it waits for', async () => {
  vi.useFakeTimers();
  const { answers, player } = scenario(['slow']);
  installMocks(answers, player);
  open();

  await act(() => vi.advanceTimersByTimeAsync(400));
  expect(screen.getByText('Searching…')).toBeTruthy();
  expect(screen.queryByText('Asking the source…')).toBeNull();
  await act(() => vi.advanceTimersByTimeAsync(8000));

  expect(screen.getByText('Asking the source…')).toBeTruthy();
});

it('never shows the end of a search that another replaced', async () => {
  let cancel: () => void = () => {};
  installMocks({
    engine_search: ({ query }) =>
      query === 'first'
        ? new Promise((_, reject) => (cancel = () => reject({ code: 'engine.cancelled', retryable: false })))
        : searchFixture,
  });
  const router = open('first');
  await screen.findByRole('heading', { level: 1, name: 'Results for “first”' });

  await act(() => router.navigate('/search?q=second'));
  await cards();
  await act(async () => cancel());
  await act(() => router.navigate(-1));

  expect(await screen.findByRole('heading', { level: 1, name: 'Results for “first”' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Retry' })).toBeNull();
});

it('names the card of a show the source gave no title', async () => {
  installMocks({ engine_search: () => [{ ...searchFixture[0], title: '' }] });
  open();

  expect(await screen.findByRole('button', { name: 'Untitled show' })).toBeTruthy();
  await expectAccessible();
});

it('asks the source once for a first search, where each version has its own results', async () => {
  const asked = vi.fn(() => searchFixture);
  const { answers, engine } = scenario(['modes']);
  installMocks(
    {
      ...answers,
      engine_search: asked,
      settings_get_all: () => ({ ...settingsFixture, 'playback.mode': 'dub' }),
    },
    {},
    true,
    engine,
  );
  open();

  await cards();

  expect(asked).toHaveBeenCalledTimes(1);
  expect(asked).toHaveBeenCalledWith({ query: 'lantern', opts: { mode: 'dub', exact: false } });
});

it('finds its results at once on the way back, however long that took', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  let searched = false;
  // The second answer never comes: what is on screen is what was kept.
  installMocks({
    engine_search: () => {
      if (searched) return new Promise(() => {});
      searched = true;
      return searchFixture;
    },
  });
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  const router = open();
  await user.click((await cards())[0]);
  await act(() => vi.advanceTimersByTimeAsync(6 * 60 * 1000));

  await act(() => router.navigate(-1));

  expect(await cards()).toHaveLength(3);
});
