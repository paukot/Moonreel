// SPDX-License-Identifier: GPL-3.0-or-later
import { QueryClientProvider } from '@tanstack/react-query';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { Suspense } from 'react';
import { afterEach, expect, it } from 'vitest';
import { installMocks } from '../api/mocks';
import { settingsFixture } from '../api/mocks/settings';
import { App } from './App';
import { createQueryClient } from './queryClient';

afterEach(clearMocks);

function open() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <Suspense>
        <App />
      </Suspense>
    </QueryClientProvider>,
  );
}

const autoNext = () => screen.findByRole<HTMLInputElement>('checkbox', { name: /next episode/ });

it('shows the version and the setting the host holds', async () => {
  installMocks();

  open();

  expect((await autoNext()).checked).toBe(true);
  expect(screen.getByText('Version 0.0.0-mock')).toBeDefined();
});

it('changes the setting in the host and reads it back', async () => {
  installMocks();
  open();

  fireEvent.click(await autoNext());

  // Checked until the host has stored the change and answered again.
  await waitFor(async () => expect((await autoNext()).checked).toBe(false));
});

it('gives the host its texts once the language is known', async () => {
  const sent: unknown[] = [];
  mockIPC((command, args) => {
    if (command === 'app_set_host_strings') sent.push(args);
    return command === 'app_bootstrap' ? { version: '1.0.0', settings: settingsFixture } : null;
  });

  open();

  // English has no host texts yet, so the map is empty.
  await waitFor(() => expect(sent).toContainEqual({ map: {} }));
});

it('shows the text of a command that failed', async () => {
  mockIPC(() => Promise.reject({ code: 'app.internal', retryable: false }));

  open();

  expect((await screen.findByRole('alert')).textContent).toBe('ProblemSomething went wrong inside Moonreel.');
});
