// SPDX-License-Identifier: GPL-3.0-or-later
// What is told of a newer Moonreel, and what the user can do about it from any screen.
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { AppUpdate } from '../../api/bindings/AppUpdate';
import { installMocks, type Answers } from '../../api/mocks';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { appOfferFixture } from '../../api/mocks/updates';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { useBannerStore } from '../engine/store';

afterEach(() => {
  clearMocks();
  useBannerStore.setState(useBannerStore.getInitialState());
});

const AVAILABLE = 'Moonreel 0.2.0 is available.';

async function open(names: ScenarioName[], more: { answers?: Answers; path?: string } = {}) {
  const { answers, player, pictures, engine, update } = scenario(names);
  installMocks({ ...answers, ...more.answers }, player, pictures, engine, undefined, undefined, update);
  openApp(more.path ?? '/history');
  await screen.findByRole('heading', { level: 1 });
  return userEvent.setup();
}

const press = async (user: ReturnType<typeof userEvent.setup>, name: string) =>
  user.click(await screen.findByRole('button', { name }));
const tell = (update: Omit<AppUpdate, 'answered'>) =>
  act(() => emit('moonreel://updates/app', { ...update, answered: true }));

it('offers a new version, downloads it and can stop that', async () => {
  const user = await open(['update']);
  await screen.findByText(AVAILABLE);
  await expectAccessible();

  await press(user, 'Install and restart');

  await screen.findByText(/^Moonreel 0\.2\.0 is being downloaded/);
  expect(screen.getByRole('progressbar').getAttribute('aria-valuenow')).toBe('40');
  await press(user, 'Cancel');
  await screen.findByText(AVAILABLE);
});

it.each([
  // The buttons of the banner stand at its end, those of the page at their start.
  ['/history', Node.DOCUMENT_POSITION_FOLLOWING],
  ['/settings/about', Node.DOCUMENT_POSITION_PRECEDING],
])('has no Cancel where Install was at %s', async (path, position) => {
  await open(['update'], { path });

  await tell({ state: { kind: 'downloading', received: 0 }, offer: appOfferFixture });

  const cancel = await screen.findByRole('button', { name: 'Cancel' });
  expect(cancel.compareDocumentPosition(screen.getByRole('progressbar'))).toBe(position);
});

it('asks before it stops downloads and playback, and does nothing without a yes', async () => {
  const user = await open(['update-busy']);
  await press(user, 'Install and restart');
  const dialog = within(await screen.findByRole('dialog', { name: 'Install Moonreel 0.2.0 now?' }));
  dialog.getByText('2 downloads will stop and go on after the restart.');
  dialog.getByText('Playback will stop.');
  const cancel = dialog.getByRole('button', { name: 'Cancel' });
  await waitFor(() => expect(document.activeElement).toBe(cancel));

  await user.click(cancel);
  screen.getByText(AVAILABLE);

  await press(user, 'Install and restart');
  await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Install and restart' }));
  await screen.findByText(/^Moonreel 0\.2\.0 is being downloaded/);
});

it('restarts into an installed version only after a yes', async () => {
  const user = await open(['update-installed']);
  await screen.findByText('Moonreel 0.2.0 is installed and runs from the next start on.');
  await expectAccessible();

  await press(user, 'Restart now');
  const dialog = within(await screen.findByRole('dialog', { name: 'Restart Moonreel now?' }));
  dialog.getByText('1 download will stop and go on after the restart.');
  await user.click(dialog.getByRole('button', { name: 'Restart now' }));

  await screen.findByText('Moonreel restarts with version 0.2.0.');
});

it('says what is new, and can leave the version out for good', async () => {
  const user = await open(['update']);
  await press(user, "What's new in 0.2.0");
  const dialog = within(await screen.findByRole('dialog', { name: "What's new in 0.2.0" }));
  dialog.getByText('Something that was not there before.');
  await expectAccessible();

  await user.click(dialog.getByRole('button', { name: 'Skip this version' }));

  await waitFor(() => expect(screen.queryByText(AVAILABLE)).toBeNull());
});

it('stays away after "Later" until there is something else to tell', async () => {
  const user = await open(['update']);
  await press(user, "What's new in 0.2.0");
  await user.click(await screen.findByRole('button', { name: 'Later' }));
  await waitFor(() => expect(screen.queryByText(AVAILABLE)).toBeNull());

  // A check that finds the same.
  await tell({ state: { kind: 'checking' }, offer: appOfferFixture });
  await tell({ state: { kind: 'idle' }, offer: appOfferFixture });
  expect(screen.queryByText(AVAILABLE)).toBeNull();

  await tell({ state: { kind: 'idle' }, offer: { ...appOfferFixture, version: '0.3.0' } });
  await screen.findByText('Moonreel 0.3.0 is available.');
});

it('stays away through an installation that was cancelled', async () => {
  const user = await open(['update']);
  await press(user, 'Dismiss');
  await waitFor(() => expect(screen.queryByText(AVAILABLE)).toBeNull());

  await tell({ state: { kind: 'downloading', received: 1, total: 2 }, offer: appOfferFixture });
  await screen.findByText(/^Moonreel 0\.2\.0 is being downloaded/);
  await tell({ state: { kind: 'idle' }, offer: appOfferFixture });

  await waitFor(() => expect(screen.queryByText(/is being downloaded/)).toBeNull());
  expect(screen.queryByText(AVAILABLE)).toBeNull();
});

it('stays away after a failure was put away, and tells of the next one', async () => {
  const failed: AppUpdate['state'] = {
    kind: 'failed',
    error: { code: 'updates.app_install_failed', params: { reason: 'disk' }, retryable: true },
  };
  const user = await open(['update-failed']);
  await press(user, 'Dismiss');
  await waitFor(() => expect(screen.queryByText(/was not installed/)).toBeNull());

  await tell({ state: { kind: 'checking' }, offer: appOfferFixture });
  await tell({ state: { kind: 'idle' }, offer: appOfferFixture });
  expect(screen.queryByText(AVAILABLE)).toBeNull();

  await tell({ state: { kind: 'downloading', received: 1, total: 2 }, offer: appOfferFixture });
  await tell({ state: failed, offer: appOfferFixture });
  await screen.findByText(/was not installed/);
});

it('leads to the page of the version where this copy cannot install it', async () => {
  const external = vi.fn(() => null);
  const user = await open(['update-announce'], { answers: { app_open_external: external } });
  await screen.findByText(AVAILABLE);
  expect(screen.queryByRole('button', { name: 'Install and restart' })).toBeNull();

  await press(user, 'Open download page');

  await waitFor(() => expect(external).toHaveBeenCalledWith({ url: appOfferFixture.page }));
});

it('has no dialog for a version without its changes', async () => {
  await open(['update-bare']);

  await screen.findByRole('button', { name: 'Install and restart' });
  expect(screen.queryByRole('button', { name: /What's new/ })).toBeNull();
});

it.each<[ScenarioName, RegExp, string[]]>([
  ['update-restarting', /^Moonreel restarts with version 0\.2\.0\.$/, []],
  [
    'update-failed',
    /was not installed\. The downloaded file is not one the project has signed/,
    ['Open download page'],
  ],
])('says how it goes at %s', async (name, text, buttons) => {
  await open([name]);

  const banner = within((await screen.findByText(text)).closest<HTMLElement>('[role=status]')!);

  expect(
    banner.getAllByRole('button').map((button) => button.getAttribute('aria-label') ?? button.textContent),
  ).toEqual([...buttons, 'Dismiss']);
});

it('says why it did not begin', async () => {
  const user = await open(['update'], {
    answers: {
      updates_install_app: () =>
        Promise.reject({ code: 'updates.app_install_failed', params: { reason: 'disk' }, retryable: true }),
    },
  });

  await press(user, 'Install and restart');

  await screen.findAllByText('The new version could not be saved. Check that there is enough free space.');
});

it.each<[ScenarioName[], string?]>([[['update-off']], [[]], [['update'], '/settings/about']])(
  'shows no banner at %j %s',
  async (names, path) => {
    await open(names, { path });

    // On its page it is said once, by the page.
    expect(screen.queryAllByText(AVAILABLE)).toHaveLength(path ? 1 : 0);
    expect(screen.queryByRole('button', { name: 'Dismiss' })).toBeNull();
  },
);

it('comes after the engine', async () => {
  const user = await open(['banner', 'update']);
  await screen.findByText(/^The source may have changed/);
  expect(screen.queryByText(AVAILABLE)).toBeNull();

  await press(user, 'Dismiss');

  await screen.findByText(AVAILABLE);
});
