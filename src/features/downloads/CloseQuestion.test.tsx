// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { CloseRequest } from '../../api/bindings/CloseRequest';
import { installMocks } from '../../api/mocks';
import { downloadFixture, downloadsMock } from '../../api/mocks/downloads';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(clearMocks);

const NAME = 'Downloads are still running';

/** The app with three downloads to go, asked to close. */
async function closeWindow(request: CloseRequest = { kind: 'ask', with_player: false, has_tray: true }) {
  const host = downloadsMock([downloadFixture(1, { state: 'downloading' }), downloadFixture(2), downloadFixture(3)]);
  const calls: unknown[][] = [];
  const answer = vi.fn(({ choice }) => {
    calls.push(['answer', choice]);
    return null;
  });
  const set = vi.fn(({ key, value }) => {
    calls.push(['set', key, value]);
    return null;
  });
  installMocks({ ...host, app_close_answer: answer, settings_set: set });
  const user = userEvent.setup();
  openApp('/downloads/queue');
  await screen.findByRole('list', { name: 'Download queue' });
  await act(() => emit('moonreel://app/close-requested', request));
  return { user, calls };
}

const dialog = () => screen.findByRole('dialog', { name: NAME });
const press = async (user: ReturnType<typeof userEvent.setup>, name: string) =>
  user.click(within(await dialog()).getByRole('button', { name }));
const gone = () => waitFor(() => expect(screen.queryByRole('dialog', { name: NAME })).toBeNull());

it('asks what is to become of the downloads, and keeps them', async () => {
  const { user, calls } = await closeWindow();

  const asked = await dialog();
  expect(asked.textContent).toContain('3 downloads are not finished.');
  // The one that changes nothing.
  await waitFor(() => expect(document.activeElement?.textContent).toBe('Cancel'));
  await expectAccessible(asked);
  await press(user, 'Keep downloading');

  await gone();
  expect(calls).toEqual([['answer', 'keep']]);
});

it('keeps the choice for the next time, before it answers', async () => {
  const { user, calls } = await closeWindow();

  await user.click(within(await dialog()).getByRole('checkbox', { name: 'Do not ask again' }));
  await press(user, 'Pause and quit');

  await waitFor(() =>
    expect(calls).toEqual([
      ['set', 'downloads.on_close', 'pause'],
      ['answer', 'pause'],
    ]),
  );
});

it('says that a player stays, and takes Escape for Cancel without keeping anything', async () => {
  const { user, calls } = await closeWindow({ kind: 'ask', with_player: true, has_tray: true });

  const asked = await dialog();
  expect(within(asked).getByRole('button', { name: 'Pause downloads' })).toBeTruthy();
  await user.click(within(asked).getByRole('checkbox', { name: 'Do not ask again' }));
  await user.keyboard('{Escape}');

  await gone();
  expect(calls).toEqual([['answer', 'cancel']]);
});

it('takes the question back when nothing is left to download', async () => {
  const { calls } = await closeWindow();
  await dialog();

  const done = { paused: false, paused_by: null, waiting: 0, active: 0, paused_jobs: 0, failed: 0, completed: 3 };
  await act(() => emit('moonreel://downloads/queue', { ...done, order: [1, 2, 3] }));

  await gone();
  expect(calls).toEqual([]);
});

it('takes the question back when the host has decided without an answer', async () => {
  const { calls } = await closeWindow({ kind: 'ask', with_player: true, has_tray: true });
  await dialog();

  await act(() => emit('moonreel://app/close-requested', { kind: 'withdrawn' }));

  await gone();
  expect(calls).toEqual([]);
});

it('words the question by whether a player is still there, and keeps the tick', async () => {
  const { user, calls } = await closeWindow({ kind: 'ask', with_player: true, has_tray: true });
  await user.click(within(await dialog()).getByRole('checkbox', { name: 'Do not ask again' }));

  await act(() => emit('moonreel://app/close-requested', { kind: 'reword', with_player: false }));

  // Said, too: nothing else tells a screen reader that the words have changed.
  expect(within(await dialog()).getByRole('status').textContent).toContain('goes on in the system tray');
  await press(user, 'Pause and quit');
  await waitFor(() =>
    expect(calls).toEqual([
      ['set', 'downloads.on_close', 'pause'],
      ['answer', 'pause'],
    ]),
  );
});

it('opens no question again for new words that come after the answer', async () => {
  const { user } = await closeWindow({ kind: 'ask', with_player: true, has_tray: true });
  await press(user, 'Cancel');
  await gone();

  await act(() => emit('moonreel://app/close-requested', { kind: 'reword', with_player: false }));

  expect(screen.queryByRole('dialog', { name: NAME })).toBeNull();
});

it('promises no system tray where there is none', async () => {
  await closeWindow({ kind: 'ask', with_player: false, has_tray: false });

  const asked = await dialog();
  expect(asked.textContent).toContain('Moonreel stays open and minimised');
  expect(asked.textContent).not.toContain('system tray');
});

it('says why the window stays where there is no tray', async () => {
  await closeWindow({ kind: 'no_tray' });

  expect(await screen.findByText(/no system tray/)).toBeTruthy();
  expect(screen.queryByRole('dialog', { name: NAME })).toBeNull();
});
