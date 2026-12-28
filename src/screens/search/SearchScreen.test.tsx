// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { metadataFixture } from '../../api/mocks/catalog';
import { scenario } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

afterEach(() => clearMocks());

const open = (query = 'lantern') => openApp(`/search?q=${query}`);
const results = () => screen.findByRole('list', { name: 'Results' });
const cards = async () => within(await results()).getAllByRole('button');

it('shows AniList search results, and opens a show by its card', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = open();

  expect(await cards()).toHaveLength(metadataFixture.length);
  expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Results for “lantern”');
  await expectAccessible();

  await user.click((await cards())[0]);
  expect(router.state.location.pathname).toBe(`/show/${metadataFixture[0].anilist_id}`);
});

it('narrows to exact matches without asking AniList again', async () => {
  const asked = vi.fn(() => metadataFixture);
  installMocks({ catalog_search_metadata: asked });
  const user = userEvent.setup();
  open(encodeURIComponent(metadataFixture[0].title_english ?? 'lantern'));

  expect(await cards()).toHaveLength(metadataFixture.length);
  await user.click(screen.getByRole('checkbox', { name: 'Exact match' }));

  expect(await cards()).toHaveLength(1);
  expect(asked).toHaveBeenCalledTimes(1);
});

it('starts with exact match on when the setting says so, and hints at it when nothing is left', async () => {
  installMocks({ settings_get_all: () => ({ ...settingsFixture, 'search.exact': true }) });
  open('no-exact-match-here');

  expect(await screen.findByText('No results for “no-exact-match-here”.')).toBeTruthy();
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
    catalog_search_metadata: () =>
      online ? metadataFixture : Promise.reject({ code: 'catalog.network', retryable: true }),
  });
  const user = userEvent.setup();
  open();

  expect(await screen.findByRole('alert')).toBeTruthy();
  await expectAccessible();
  online = true;
  await user.click(screen.getByRole('button', { name: 'Retry' }));

  expect(await cards()).toHaveLength(metadataFixture.length);
});

it('keeps Retry while the search is asked for again', async () => {
  const read = unreadable();
  installMocks({ catalog_search_metadata: read.answer });
  const user = userEvent.setup();
  open();

  await screen.findByRole('alert');
  await pressAndFail(user, read);

  read.recover(() => metadataFixture);
  await user.click(screen.getByRole('button', { name: 'Retry' }));
  expect(await cards()).toHaveLength(metadataFixture.length);
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 })));
});

it('shows a skeleton while waiting for AniList', async () => {
  vi.useFakeTimers();
  const { answers, player } = scenario(['slow']);
  installMocks(answers, player);
  open();

  await act(() => vi.advanceTimersByTimeAsync(400));
  expect(screen.getByText('Searching…')).toBeTruthy();
});
