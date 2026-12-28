// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { playingFixture } from '../../api/mocks/player';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';

afterEach(clearMocks);

function open(path: string, names: ScenarioName[] = [], more: Answers = {}) {
  const { answers, player, pictures, app, setup } = scenario(names);
  installMocks({ ...answers, ...more }, player, pictures, app, setup);
  openApp(path);
  return userEvent.setup();
}

const focused = async (name: string) => {
  const row = await screen.findByRole('heading', { level: 3, name });
  await waitFor(() => expect(document.activeElement).toBe(row));
};

it('leads from a missing player error in the player bar to the Video player row in Tools', async () => {
  const user = open('/search');
  await screen.findByRole('heading', { level: 1, name: 'Search' });

  await act(() =>
    emit('moonreel://player/state', {
      ...playingFixture,
      state: 'error',
      error: { code: 'player.no_backend', params: { reason: 'not_installed' }, retryable: false },
    }),
  );
  await user.click(await screen.findByRole('button', { name: 'Open Tools' }));

  await focused('Video player');
});
