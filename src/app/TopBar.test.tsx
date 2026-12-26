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
  const field = screen.getByRole('searchbox', { name: 'Search' });

  await user.type(field, 'tide{Enter}');
  // The field knows the search once the page shows it.
  await screen.findByRole('heading', { level: 1, name: 'Results for “tide”' });
  await user.type(field, '{Enter}');
  await user.type(field, ' {Enter}');
  await act(() => router.navigate(-1));

  await waitFor(() => expect(router.state.location.search).toBe(''));
});
