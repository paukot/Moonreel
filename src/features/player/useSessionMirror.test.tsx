// SPDX-License-Identifier: GPL-3.0-or-later
import { QueryClientProvider } from '@tanstack/react-query';
import { emit } from '@tauri-apps/api/event';
import { act, renderHook } from '@testing-library/react';
import { MemoryRouter } from 'react-router';
import { expect, it } from 'vitest';
import { installMocks } from '../../api/mocks';
import { createQueryClient } from '../../app/queryClient';
import { useSessionMirror } from './useSessionMirror';

const OF_ONE = [
  ['catalog_show', 'anilist-1'],
  ['local_show_files', 1],
];
const OF_ANOTHER = [
  ['catalog_show', 'anilist-2'],
  ['local_show_files', 2],
  ['local_unmatched_list'],
  ['local_roots_list'],
];
const OF_ALL = [
  ['catalog_rows', ['continue']],
  ['catalog_taste'],
  ['library_list', 'watching'],
  ['history_list'],
  ['local_availability'],
];

it.each([
  ['the show it names and the lists it may be on', 1, [...OF_ONE, ...OF_ALL]],
  ['everything, where it names none', null, [...OF_ONE, ...OF_ANOTHER, ...OF_ALL]],
])('reads again %s after a change in the library', async (_, anilist_id, old) => {
  installMocks();
  const client = createQueryClient();
  const keys = [...OF_ONE, ...OF_ANOTHER, ...OF_ALL];
  for (const key of keys) client.setQueryData(key, []);
  renderHook(useSessionMirror, {
    wrapper: ({ children }) => (
      <QueryClientProvider client={client}>
        <MemoryRouter>{children}</MemoryRouter>
      </QueryClientProvider>
    ),
  });

  await act(() => emit('moonreel://library/changed', { anilist_id }));

  expect(keys.filter((key) => client.getQueryState(key)?.isInvalidated)).toEqual(
    keys.filter((key) => old.includes(key)),
  );
});
