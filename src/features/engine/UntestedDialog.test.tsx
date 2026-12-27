// SPDX-License-Identifier: GPL-3.0-or-later
// The way of the newest ani-cli, as the user goes it.
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { enginePacksFixture, newerPackFixture, untestedScriptFixture } from '../../api/mocks/engine';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { useUntested } from './untested';

afterEach(() => {
  clearMocks();
  useUntested.setState(useUntested.getInitialState());
});

const OPEN = 'Try newest ani-cli (untested)';
const FETCH = 'Download and check';
const USE = 'Use this version';
const step = (name: string | RegExp) => screen.findByRole('dialog', { name });
const press = (user: ReturnType<typeof userEvent.setup>, name: string) =>
  user.click(within(screen.getByRole('dialog')).getByRole('button', { name }));
/** The safe button has the focus. */
const safe = (name: string) => waitFor(() => expect(document.activeElement?.textContent).toBe(name));
/** An answer that comes when the test says so. */
function later() {
  let resolve: (answer: unknown) => void = () => undefined;
  const promise = new Promise<unknown>((done) => {
    resolve = done;
  });
  return { answer: () => promise, resolve };
}

async function open(names: ScenarioName[] = [], more: Answers = {}) {
  const { answers, player, pictures, engine } = scenario(names);
  installMocks({ ...answers, ...more }, player, pictures, engine);
  openApp('/settings/engine');
  const user = userEvent.setup();
  await user.click(await screen.findByRole('button', { name: OPEN }));
  await step('Try the newest ani-cli?');
  return user;
}

it('offers no second test of a version that is being tested', async () => {
  const user = await open(['engine-untested-testing']);

  await press(user, FETCH);

  const known = await step('Testing ani-cli 0.1.0');
  within(known).getByText(/^It is already being tested/);
  expect(within(known).getAllByRole('button')).toHaveLength(1);
});

it('explains, shows what came, tests it and uses it, with the focus on the safe button', async () => {
  const user = await open();
  await safe('Cancel');
  await expectAccessible();

  await press(user, FETCH);
  const found = await step('Use ani-cli 0.1.0?');
  await safe('Discard');
  within(found).getByText(/^5f0c3a1b9d2e/);
  await expectAccessible();

  await press(user, USE);
  await step('ani-cli 0.1.0 is in use');
  await safe('Done');
  await user.keyboard('{Enter}');

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  // The page and the top bar say it from then on.
  await screen.findByText('Untested engine in use');
  screen.getByRole('link', { name: 'Untested engine' });
});

it('runs nothing at a second Enter', async () => {
  const accept = vi.fn();
  const user = await open([], { engine_accept_untested: accept });
  await safe('Cancel');

  await user.tab();
  await user.keyboard('{Enter}');
  await step('Use ani-cli 0.1.0?');
  await safe('Discard');
  await user.keyboard('{Enter}');

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(accept).not.toHaveBeenCalled();
});

it('goes one step at a double click, and is not closed by a click outside', async () => {
  const fetched = later();
  const accept = vi.fn();
  const user = await open([], { engine_fetch_untested: fetched.answer, engine_accept_untested: accept });

  await user.dblClick(within(screen.getByRole('dialog')).getByRole('button', { name: FETCH }));
  await screen.findByText('Downloading…');
  fireEvent.click(screen.getByRole('button', { name: 'Cancel' }), { detail: 2 });
  await user.click(document.querySelector('[role=presentation]')!);
  await act(async () => fetched.resolve(untestedScriptFixture));

  await step('Use ani-cli 0.1.0?');
  fireEvent.click(screen.getByRole('button', { name: USE }), { detail: 2 });
  expect(accept).not.toHaveBeenCalled();
});

it('says that a pin goes', async () => {
  await open(['engine-pinned']);

  screen.getByText('If it passes, the version you pinned is unpinned.');
});

it('drops what comes after the dialog was closed', async () => {
  const fetched = later();
  const discard = vi.fn(() => null);
  const user = await open([], { engine_fetch_untested: fetched.answer, engine_discard_untested: discard });
  await press(user, FETCH);
  await screen.findByText('Downloading…');

  await press(user, 'Cancel');
  await act(async () => fetched.resolve(untestedScriptFixture));

  expect(discard).toHaveBeenCalledOnce();
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(useUntested.getState().phase.at).not.toBe('found');
});

it.each<[ScenarioName, string, RegExp, string | null]>([
  ['untested-fails', 'The newest ani-cli did not work', /^Episode list: /, null],
  ['untested-unclear', 'Could not test it', /^Search: /, 'Test again'],
])('says that nothing was changed at %s', async (name, title, why, again) => {
  const user = await open([name]);
  await press(user, FETCH);
  await step('Use ani-cli 0.1.0?');
  await press(user, USE);

  const dialog = await step(title);
  within(dialog).getByText(why);
  within(dialog).getByText('Nothing was changed. Moonreel goes on with the engine it had.');
  expect(
    within(dialog)
      .queryAllByRole('button')
      .map((one) => one.textContent),
  ).toEqual(again ? ['Close', again] : ['Close']);
  await safe('Close');
});

it('does not speak of an engine that is not there', async () => {
  const user = await open(['engine-none', 'untested-fails']);
  await press(user, FETCH);
  await step('Use ani-cli 0.1.0?');
  await press(user, USE);

  within(await step('The newest ani-cli did not work')).getByText(/still has no engine that works/);
});

it.each<[ScenarioName, string | null]>([
  ['untested-offline', 'Retry'],
  ['untested-rejected', null],
  ['untested-revoked', null],
])('says why it was not fetched: %s', async (name, again) => {
  const user = await open([name]);
  await press(user, FETCH);

  const dialog = await screen.findByRole('dialog', { name: /^(?!Try)/ });
  await within(dialog).findByRole('alert');
  expect(
    within(dialog)
      .queryAllByRole('button')
      .map((one) => one.textContent),
  ).toEqual(again ? ['Close', again] : ['Close']);
});

it('fetches again what was held too long', async () => {
  const user = await open(['untested-expired']);
  await press(user, FETCH);
  await step('Use ani-cli 0.1.0?');
  await press(user, USE);
  await screen.findByRole('button', { name: 'Download again' });

  await press(user, 'Download again');

  await step('Use ani-cli 0.1.0?');
});

it('offers the checked version of the same script instead', async () => {
  const user = await open(['untested-listed']);
  await press(user, FETCH);
  await step('This version has been checked');
  await press(user, 'Install checked version');

  // The host tells of it in a toast, which is a dialog too.
  await waitFor(() => expect(screen.queryByRole('dialog', { name: 'This version has been checked' })).toBeNull());
  await screen.findByText('Working');
  expect(screen.queryByText('Untested engine')).toBeNull();
});

it('says at a checked version that another one is pinned, and unpins it', async () => {
  const user = await open(['untested-listed', 'engine-pinned']);
  await press(user, FETCH);
  within(await step('This version has been checked')).getByText(/^ani-cli 0\.0\.0 is pinned\./);

  await press(user, 'Unpin and update');

  await waitFor(() => expect(screen.queryByRole('button', { name: 'Unpin' })).toBeNull());
  expect(within(screen.getByRole('list', { name: 'Versions' })).queryByText('Pinned')).toBeNull();
});

it.each([
  ['failed', /it did not pass its test/],
  ['unclear', /it could not be tested/],
  ['passed', /Moonreel could not use it/],
])('says what became of a checked version whose test %s, when it is not in use', async (test, words) => {
  const pack = { ...newerPackFixture, installed: true, test };
  const user = await open(['untested-listed'], {
    engine_install_pack: () => ({ ...enginePacksFixture, packs: [pack, ...enginePacksFixture.packs] }),
  });
  await press(user, FETCH);
  await step('This version has been checked');
  await press(user, 'Install checked version');

  await screen.findByText(words);
});

it('has nothing to offer when the newest is in use', async () => {
  const user = await open(['untested-same']);
  await press(user, FETCH);

  const dialog = await step('You already have the newest version');
  expect(within(dialog).queryAllByRole('button')).toHaveLength(1);
});

it.each([
  ['passed', 'Untested engine in use', 'The test of ani-cli 0.1.0 passed. Moonreel uses it now.'],
  ['failed', 'Engine not changed', 'ani-cli 0.1.0 did not work.'],
  ['unclear', 'Engine not changed', 'ani-cli 0.1.0 could not be tested.'],
])('goes on with the test when it is closed, and tells that it %s', async (verdict, title, message) => {
  const tested = later();
  const user = await open([], { engine_accept_untested: tested.answer });
  await press(user, FETCH);
  await step('Use ani-cli 0.1.0?');
  await press(user, USE);
  await step('Testing ani-cli 0.1.0');

  await press(user, 'Close');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  // Opened again meanwhile, it shows the test and does not begin another.
  await user.click(screen.getByRole('button', { name: OPEN }));
  await step('Testing ani-cli 0.1.0');
  await press(user, 'Close');
  await act(async () => tested.resolve({ verdict, stopped: null }));

  await screen.findByText(message);
  expect(screen.getAllByText(title).length).toBeGreaterThan(0);
});

it('opens the changes of ani-cli in the browser', async () => {
  const external = vi.fn(() => null);
  const user = await open([], { app_open_external: external });
  await press(user, FETCH);
  await step('Use ani-cli 0.1.0?');

  await press(user, 'See its changes on GitHub');

  expect(external).toHaveBeenCalledWith({ url: 'https://github.com/pystardust/ani-cli/commits/master/ani-cli' });
});
