// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it } from 'vitest';
import { installMocks } from '../api/mocks';
import { openApp } from '../test/app';

afterEach(() => clearMocks());

it('adds no history entry for the same search, so that Back leaves it', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp();
  await screen.findByRole('heading', { level: 1, name: 'Search' });
  const field = screen.getByRole('combobox', { name: 'Search' });

  await user.type(field, 'tide{Enter}');
  // The field knows the search once the page shows it.
  await screen.findByRole('heading', { level: 1, name: 'Results for “tide”' });
  await user.type(field, '{Enter}');
  await user.type(field, ' {Enter}');
  await act(() => router.navigate(-1));

  await waitFor(() => expect(router.state.location.search).toBe(''));
});

const searchField = async () => {
  await screen.findByRole('heading', { level: 1, name: 'Search' });
  return screen.getByRole<HTMLInputElement>('combobox', { name: 'Search' });
};

it('keeps what was typed when Escape leaves the field', async () => {
  installMocks({ history_recent_searches: () => [] });
  const user = userEvent.setup();
  openApp();
  const field = await searchField();

  await user.type(field, 'tide');
  await user.keyboard('{Escape}');

  expect(field.value).toBe('tide');
  expect(document.activeElement).not.toBe(field);
});

it('does not open the recent searches by itself once there are some', async () => {
  let made: string[] = [];
  installMocks({
    history_recent_searches: () => made,
    history_record_search: ({ query }) => {
      made = [String(query)];
      return null;
    },
  });
  const user = userEvent.setup();
  const router = openApp();

  await user.type(await searchField(), 'tide{Enter}');
  await screen.findByRole('heading', { level: 1, name: 'Results for “tide”' });
  await act(() => router.navigate('/search'));
  await screen.findByRole('region', { name: 'Recent searches' });

  expect(screen.queryByRole('listbox')).toBeNull();
});
