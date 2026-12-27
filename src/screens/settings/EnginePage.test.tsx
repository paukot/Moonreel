// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { enginePacksFixture as packsFixture, engineStatusFixture } from '../../api/mocks/engine';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { errorText } from '../../app/errorText';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(clearMocks);

const section = (name: string) => screen.findByRole('region', { name });
const button = (name: string) => screen.getByRole('button', { name });

/** The page, once it is drawn. */
async function open(names: ScenarioName[] = [], more: Answers = {}) {
  const { answers, player, pictures, engine } = scenario(names);
  installMocks({ ...answers, ...more }, player, pictures, engine);
  openApp('/settings/engine');
  await section('Status');
  return userEvent.setup();
}

it.each<[ScenarioName[], string, string | RegExp]>([
  [[], 'Working', 'Moonreel finds shows, episodes and streams with it.'],
  [['engine-unused'], 'Not used yet', /has not asked the source/],
  [['limited'], 'Limited', /do not fit together/],
  [['engine-forced'], 'Limited', 'Moonreel was started in limited mode.'],
  [['engine-broken'], 'Not working', 'Last try failed'],
  [['engine-none'], 'Not working', 'The engine files were changed or damaged.'],
  [['engine-one-failure'], 'Working', 'Last try failed'],
  [['engine-untested'], 'Untested engine in use', /A newer checked version takes its place/],
  // Nothing takes its place where no list is trusted.
  [['engine-untested', 'engine-no-keys'], 'Untested engine in use', /not checked for Moonreel\.$/],
])('says of an engine that is %j: %s', async (names, word, reason) => {
  // The later scene would replace the list of packs, which says nothing here.
  await open(names);

  const status = await section('Status');
  // The first: the mode below can be the same word.
  expect(within(status).getAllByText(word)[0].className).toContain('text-title');
  within(status).getByText(typeof reason === 'string' ? new RegExp(`^${reason}`) : reason);
  await expectAccessible();
});

it('says what a reset of the engine page loses', async () => {
  const chosen = { ...settingsFixture, 'engine.curl_impersonate_path': '/opt/tools/curl_chrome136' };
  const user = await open([], { settings_get_all: () => chosen });

  await user.click(button('Reset this page'));

  const dialog = await screen.findByRole('dialog', { name: 'Reset this page?' });
  expect(within(dialog).getByText(/curl-impersonate program you chose/)).toBeTruthy();
});

it('tells each step of a test, also the one that was not run', async () => {
  const user = await open(['engine-broken']);

  await user.click(button('Test now'));

  const steps = (await screen.findByText('The test failed')).parentElement!;
  expect(within(steps).getAllByRole('listitem')).toHaveLength(3);
  expect(
    within(steps)
      .getAllByRole('listitem')
      .map((step) => /Passed|Failed|Not run/.exec(step.textContent)?.[0]),
  ).toEqual(['Passed', 'Failed', 'Not run']);
  await expectAccessible();
});

it('says how long a test can take while it runs', async () => {
  const user = await open(['engine-slow']);

  await user.click(button('Test now'));

  await screen.findByText(/^Testing\. This can take/);
});

it('says after a reload that a test still runs, and offers no second one', async () => {
  await open(['engine-testing']);

  screen.getByText(/^Testing\. This can take/);
  expect(button('Test now').getAttribute('aria-busy')).toBe('true');
  expect(within(await section('Versions')).getAllByRole('listitem')[0].textContent).toMatch(/Being tested/);
});

it('does not draw the result of a test for another version', async () => {
  const user = await open();
  await user.click(button('Test now'));
  await screen.findByText('The test passed');

  await user.click(button('Use 0.0.0-fixture-0'));

  await screen.findByText('0.0.0-fixture-0 is in use and pinned.');
  await waitFor(() => expect(screen.queryByText('The test passed')).toBeNull());
});

it('repairs an engine that is not there, and keeps the focus', async () => {
  const user = await open(['engine-none']);

  await user.click(button('Repair'));

  const heading = await screen.findByText('Not used yet');
  button('Test now');
  // And not the button that has taken its place: a second Enter would ask the source.
  expect(document.activeElement).toBe(heading);
});

it('says what else there is to do when a repair did not help', async () => {
  const user = await open(['engine-none'], {
    engine_repair: () => Promise.reject({ code: 'engine.pack_invalid', retryable: false }),
  });

  await user.click(button('Repair'));

  await screen.findByText(/^The repair did not help/);
});

it('says of an engine that was withdrawn what can help, until there is one', async () => {
  const user = await open(['engine-withdrawn']);
  await user.click(button('Repair'));
  await screen.findByText(/this version was withdrawn/);
  expect(screen.queryByText('Up to date')).toBeNull();

  await act(() => emit('moonreel://engine/status', engineStatusFixture));

  await screen.findByText('Working');
  expect(screen.queryByRole('alert')).toBeNull();
});

it.each<[ScenarioName, string | RegExp, string | null]>([
  ['engine-unused', 'Not checked yet', null],
  ['engine-update', 'ani-cli 0.0.1 is available.', 'Install'],
  ['engine-waiting', /uses it once its test has passed/, 'Test and use'],
  ['engine-new-failed', /did not pass its test, so Moonreel does not use it/, 'Test again'],
  ['engine-needs-app', 'The newest engine needs Moonreel 9.0.0 or later.', null],
  ['engine-check-fails', 'Could not check for engine updates.', null],
  ['engine-pinned', /^ani-cli 0\.0\.0 is pinned/, 'Unpin'],
])('tells of the updates at %s', async (name, text, action) => {
  await open([name]);

  const updates = await section('Updates');
  within(updates).getByText(text);
  const offered = within(updates)
    .getAllByRole('button')
    .map((one) => one.textContent);
  expect(offered).toEqual(action ? ['Check now', action] : ['Check now']);
  expect(within(updates).queryByText('Up to date')).toBeNull();
});

it('offers no check and no switch where no list is trusted', async () => {
  await open(['engine-no-keys']);

  const updates = await section('Updates');
  within(updates).getByText(/^This build of Moonreel gets no checked engine updates/);
  expect(within(updates).queryByRole('button')).toBeNull();
  expect(within(updates).queryByRole('switch')).toBeNull();
  expect(within(updates).queryByText('Could not check for engine updates.')).toBeNull();
  button('Try newest ani-cli (untested)');
});

it('can take a pin away where no list is trusted', async () => {
  const user = await open(['engine-no-keys-pinned']);

  const updates = await section('Updates');
  within(updates).getByText(/^ani-cli 0\.0\.0 is pinned: Moonreel keeps it/);
  expect(within(updates).queryByRole('button', { name: 'Check now' })).toBeNull();
  await user.click(within(updates).getByRole('button', { name: 'Unpin' }));

  await waitFor(() => expect(within(updates).queryByRole('button')).toBeNull());
  expect(document.activeElement).toBe(within(updates).getByRole('status'));
});

it('keeps why a check failed on the page', async () => {
  const user = await open([], {
    engine_check_updates: () => Promise.reject({ code: 'updates.manifest_unreachable', retryable: true }),
    engine_packs: (() => {
      const { engine } = scenario(['engine-check-fails']);
      let asked = 0;
      const { enginePacks } = { enginePacks: engine.packs };
      return () => ({ ...packsFixture, ...(asked++ ? enginePacks : {}) });
    })(),
  });

  await user.click(button('Check now'));

  await screen.findByText('Could not check for engine updates.');
});

it('says once that an update was found but not installed', async () => {
  const user = await open(['engine-install-fails']);

  await user.click(button('Check now'));

  const { title } = errorText({ code: 'updates.pack_install_failed' });
  await waitFor(() => expect(screen.getAllByText(title, { selector: 'h2' })).toHaveLength(1));
  expect(within(await section('Updates')).queryByText(title)).toBeNull();
});

it('installs the newest checked version', async () => {
  const user = await open(['engine-update']);

  await user.click(button('Install'));

  const versions = await section('Versions');
  await waitFor(() =>
    expect(within(versions).getAllByRole('listitem')[0].textContent).toMatch(/^0\.0\.1-fixture-1In use/),
  );
  await screen.findByText('Up to date');
  // The button is gone with what it offered.
  expect(document.activeElement).toBe(button('Check now'));
});

it('offers an older version for use only, which pins it', async () => {
  const user = await open();

  expect(screen.queryByRole('button', { name: 'Install' })).toBeNull();
  await user.click(button('Use 0.0.0-fixture-0'));

  await screen.findByText('0.0.0-fixture-0 is in use and pinned.');
  await screen.findByText(/^ani-cli 0\.0\.0 is pinned/);
  expect(document.activeElement).toBe(screen.getByRole('list', { name: 'Versions' }));

  await user.click(button('Unpin'));
  await waitFor(() => expect(screen.queryByRole('button', { name: 'Unpin' })).toBeNull());
});

it('offers no use of a version that was withdrawn', async () => {
  await open(['engine-revoked']);

  screen.getByText('Withdrawn');
  button('Remove 0.0.0-fixture-0');
  expect(screen.queryByRole('button', { name: 'Use 0.0.0-fixture-0' })).toBeNull();
});

it('asks before it removes a version', async () => {
  const user = await open();

  await user.click(button('Remove 0.0.0-fixture-0'));
  const dialog = await screen.findByRole('dialog', { name: 'Remove this version?' });
  const cancel = within(dialog).getByRole('button', { name: 'Cancel' });
  await waitFor(() => expect(document.activeElement).toBe(cancel));
  await user.click(within(dialog).getByRole('button', { name: 'Remove' }));

  await screen.findByText('0.0.0-fixture-0 was removed.');
  expect(screen.queryByRole('button', { name: 'Use 0.0.0-fixture-0' })).toBeNull();
});

it('leaves the untested engine for a checked one', async () => {
  const user = await open(['engine-untested']);

  await user.click(button('Remove untested engine'));
  const dialog = await screen.findByRole('dialog', { name: 'Remove the untested engine?' });
  await user.click(within(dialog).getByRole('button', { name: 'Remove untested engine' }));

  await waitFor(() => expect(screen.queryByText('Untested engine in use')).toBeNull());
  expect(screen.queryByText('Untested engine')).toBeNull();
});

it.each<[ScenarioName, RegExp]>([
  ['engine-untested', /passed its test and is in use\.$/],
  ['engine-untested-testing', /^ani-cli 0\.1\.0 is being tested\.$/],
  ['engine-untested-failed', /did not work\. Nothing was changed\.$/],
  ['engine-untested-unclear', /could not be tested\. Nothing was changed\.$/],
])('still says after a restart how the newest ani-cli did: %s', async (name, text) => {
  await open([name]);

  within(await section('Newest ani-cli')).getByText(text);
});

it('says why the engine cannot be read, and tries again', async () => {
  let works = false;
  const packs = vi.fn(() => (works ? packsFixture : Promise.reject({ code: 'storage.io', retryable: true })));
  installMocks({ engine_packs: packs });
  const user = userEvent.setup();
  openApp('/settings/engine');

  const again = await screen.findByRole('button', { name: 'Retry' });
  works = true;
  await user.click(again);

  await section('Versions');
});
