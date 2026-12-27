// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import i18next from 'i18next';
import { afterEach, expect, it, vi } from 'vitest';
import { commands } from '../../api/commands';
import { installMocks, type Answers } from '../../api/mocks';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { selfTestFixture } from '../../api/mocks/engine';
import { systemCopiesFixture, type SetupScene } from '../../api/mocks/setup';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(async () => {
  clearMocks();
  await i18next.changeLanguage('en');
});

/** The app of someone who has not been through the first run. */
function open(names: ScenarioName[] = [], more: Answers = {}, scene: SetupScene = {}, beforeStart?: () => void) {
  const { answers, player, pictures, engine, setup } = scenario(['setup-new', ...names]);
  // The object of the test itself, so that it can change what the mock reads later.
  installMocks({ ...answers, ...more }, player, pictures, engine, Object.assign(scene, { ...setup, ...scene }));
  beforeStart?.();
  const router = openApp('/');
  return { router, user: userEvent.setup() };
}

type User = ReturnType<typeof userEvent.setup>;

const step = (name: string) => screen.findByRole('heading', { level: 1, name });
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const press = async (user: User, name: string | RegExp) => user.click(await screen.findByRole('button', { name }));

/** Step 2, with its tools. */
async function toTools(user: User) {
  await user.click(await screen.findByRole('checkbox'));
  await press(user, 'Continue');
  await screen.findByRole('heading', { level: 2, name: 'Video player' });
}

async function toCheck(user: User) {
  await toTools(user);
  await press(user, 'Continue');
  await step('Checking that it works');
}

it('starts every new installation at the notice, which has to be accepted', async () => {
  const accept = vi.fn(() => ({ completed: false, notice_accepted: true, anicli_import_offered: false }));
  const { router, user } = open([], { setup_accept_notice: accept });

  const heading = await step('Moonreel');
  expect(router.state.location.pathname).toBe('/setup');
  expect(document.activeElement).toBe(heading);
  expect(screen.queryByRole('navigation')).toBeNull();
  expect(button('Continue').hasAttribute('disabled')).toBe(true);
  await expectAccessible();

  await user.click(screen.getByRole('checkbox'));
  expect(accept).not.toHaveBeenCalled();
  await user.click(button('Continue'));

  await step('What Moonreel needs');
  expect(accept).toHaveBeenCalledOnce();
});

/** The queries tell their readers of an answer in a task of its own, which this lets run. */
const told = () => act(() => new Promise<void>((resolve) => setTimeout(resolve)));

/** Holds back the host's answer to the `nth` ask of `command`, until `arrive` is called. */
function holdAnswer(command: string, nth: number) {
  type Invoke = (...args: unknown[]) => Promise<unknown>;
  const host = (window as unknown as { __TAURI_INTERNALS__: { invoke: Invoke } }).__TAURI_INTERNALS__;
  const invoke = host.invoke;
  let asks = 0;
  let release = () => {};
  const held = new Promise<void>((resolve) => (release = resolve));
  const answered = vi.fn();
  host.invoke = async (...args) => {
    if (args[0] !== command || ++asks !== nth) return invoke(...args);
    await held;
    const answer = await invoke(...args);
    answered();
    return answer;
  };
  return {
    async arrive() {
      release();
      await waitFor(() => expect(answered).toHaveBeenCalled());
      await told();
    },
  };
}

const ticked = (box: HTMLElement) => box.isConnected && box.getAttribute('aria-checked') === 'true';

// Each is asked for as the first step comes up, and may answer after the box was ticked.
it.each([
  ['history_import_anicli', 1],
  ['app_show_window', 1],
  ['app_set_host_strings', 1],
  ['app_bootstrap', 2],
  ['settings_get_all', 2],
])('keeps the tick when %s answers after it (ask %i)', async (command, nth) => {
  let answer!: ReturnType<typeof holdAnswer>;
  const { user } = open([], {}, {}, () => (answer = holdAnswer(command, nth)));
  const box = await screen.findByRole('checkbox');
  await user.click(box);

  await answer.arrive();

  expect(ticked(box)).toBe(true);
  expect(button('Continue').hasAttribute('disabled')).toBe(false);
});

it.each(['app_bootstrap', 'settings_get_all'])('draws no box to tick before %s has answered', async (command) => {
  let answer!: ReturnType<typeof holdAnswer>;
  const { user } = open([], {}, {}, () => (answer = holdAnswer(command, 1)));
  await told();
  expect(screen.queryByRole('checkbox')).toBeNull();

  await answer.arrive();
  const box = await screen.findByRole('checkbox');
  await user.click(box);

  expect(ticked(box)).toBe(true);
});

it('keeps the tick when the language is changed', async () => {
  const { user } = open();
  const box = await screen.findByRole('checkbox');
  await user.click(box);

  await user.click(screen.getByRole('combobox', { name: 'Language' }));
  await user.click(await screen.findByRole('option', { name: 'Pseudo-locale' }));
  await waitFor(() => expect(document.documentElement.lang).toBe('en-XA'));

  expect(ticked(box)).toBe(true);
});

it('raises no toast about an engine update, which would lead out of the setup', async () => {
  // As the host does: what it held back comes once the window is to be shown, which is while
  // the address is still changing to that of the setup.
  open([], {
    app_show_window: () => {
      void emit('moonreel://updates/available', { kind: 'engine', pack: '0.0.0-fixture-2', version: '0.0.1' });
      return null;
    },
  });

  await step('Moonreel');

  expect(screen.queryByText('Engine update available')).toBeNull();
});

it('stays in the setup whatever key is pressed', async () => {
  const { router, user } = open();
  await step('Moonreel');

  for (const keys of ['{Control>}1{/Control}', '{Control>},{/Control}', '{Control>}k{/Control}', '/', '{Escape}']) {
    await user.keyboard(keys);
  }

  expect(router.state.location.pathname).toBe('/setup');
  expect(screen.getByRole('heading', { level: 1, name: 'Moonreel' })).toBeTruthy();
});

it('says what the notice means, and Escape closes only that', async () => {
  const { user } = open();

  await press(user, 'What does this mean?');

  const dialog = await screen.findByRole('dialog', { name: 'What this means' });
  expect(within(dialog).getByText(/does not host, store or distribute any video/)).toBeTruthy();
  expect(within(dialog).getByText('graphql.anilist.co')).toBeTruthy();
  await expectAccessible(dialog);

  await user.keyboard('{Escape}');

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(screen.getByRole('heading', { level: 1, name: 'Moonreel' })).toBeTruthy();
});

it('keeps the notice accepted on the way back, by Escape and by Alt and the arrow', async () => {
  const { user } = open();
  await toTools(user);
  expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 }));

  await user.keyboard('{Escape}');

  expect((await screen.findByRole('checkbox')).getAttribute('aria-checked')).toBe('true');
  await user.click(button('Continue'));
  await step('What Moonreel needs');

  await user.keyboard('{Alt>}{ArrowLeft}{/Alt}');

  expect(await step('Moonreel')).toBeTruthy();
});

it('does not let the second click of a double one take the next step', async () => {
  const { user } = open();
  await toTools(user);

  fireEvent.click(button('Continue'), { detail: 2 });

  expect(screen.getByRole('heading', { level: 1, name: 'What Moonreel needs' })).toBeTruthy();
});

it('cannot go on without a player, and installs nothing by itself', async () => {
  const install = vi.fn(() => null);
  const load = vi.fn(() => null);
  const test = vi.fn(() => selfTestFixture);
  const { user } = open(['tools-nolist'], { setup_install: install, setup_load_list: load, engine_self_test: test });

  await toTools(user);

  expect(screen.getByText('Continue needs a shell and a video player.')).toBeTruthy();
  expect(screen.getByText('sudo pacman -S --needed mpv yt-dlp ffmpeg')).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Install/ })).toBeNull();
  fireEvent.click(button('Continue'));
  expect(screen.getByRole('heading', { level: 1, name: 'What Moonreel needs' })).toBeTruthy();
  await expectAccessible();
  expect(install).not.toHaveBeenCalled();
  expect(load).not.toHaveBeenCalled();
  expect(test).not.toHaveBeenCalled();
});

it('installs what downloads lack in one press', async () => {
  const { user } = open(['tools-missing']);
  await toTools(user);

  await press(user, /^Install missing/);

  await waitFor(() => expect(screen.queryByRole('button', { name: /^Install missing/ })).toBeNull());
});

it('checks once on the way to step 3 and not again on the way back to it', async () => {
  const test = vi.fn(() => selfTestFixture);
  const { user } = open([], { engine_self_test: test });
  await toTools(user);
  // Said before the press that starts it.
  expect(screen.getByText(/it asks the source for one show/)).toBeTruthy();
  expect(test).not.toHaveBeenCalled();

  await press(user, 'Continue');

  expect(await screen.findByText('It works.')).toBeTruthy();
  await expectAccessible();

  await press(user, 'Back');
  // Nothing is asked from here again, and nothing says so.
  expect(screen.getByRole('heading', { level: 2, name: 'Video player' })).toBeTruthy();
  expect(screen.queryByText(/it asks the source for one show/)).toBeNull();
  await press(user, 'Continue');

  expect(await screen.findByText('It works.')).toBeTruthy();
  expect(test).toHaveBeenCalledOnce();
});

it('can be skipped while the check runs', async () => {
  const { user } = open(['history-missing'], { engine_self_test: () => new Promise(() => {}) });
  await toCheck(user);
  expect(screen.getAllByText('Checking…').length).toBeGreaterThan(0);
  await expectAccessible();

  await press(user, 'Skip the check');

  expect(await screen.findByRole('heading', { level: 1, name: 'Home' })).toBeTruthy();
});

it('offers to check again when the check fails, without turning that into a skip', async () => {
  const failed = {
    ...selfTestFixture,
    steps: [{ operation: 'search', duration_ms: 9, error: { code: 'engine.parse_failed', retryable: false } }],
  };
  let answer: (value: unknown) => void = () => {};
  const test = vi.fn<() => unknown>(() => failed);
  const { user } = open([], { engine_self_test: test });
  await toCheck(user);
  await screen.findByRole('button', { name: 'Continue anyway' });
  await expectAccessible();

  test.mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));
  await user.click(button('Check again'));

  // The one that was pressed stays where it was, and busy.
  expect(button('Check again').getAttribute('aria-busy')).toBe('true');
  expect(button('Skip the check')).toBeTruthy();
  answer(selfTestFixture);

  expect(await screen.findByText('It works.')).toBeTruthy();
  await waitFor(() => expect(document.activeElement).toBe(button(/^(Continue|Finish)$/)));
  expect(test).toHaveBeenCalledTimes(2);
});

it('runs the check anew after the tools were gone back to for a failure', async () => {
  const failed = {
    ...selfTestFixture,
    steps: [
      {
        operation: 'search',
        duration_ms: 9,
        error: { code: 'engine.dependency_missing', params: { program: 'sed' }, retryable: false },
      },
    ],
  };
  const test = vi.fn(() => failed);
  const { user } = open([], { engine_self_test: test });
  await toCheck(user);

  await press(user, 'Go back to the tools');
  await press(user, 'Continue');

  await screen.findByRole('button', { name: 'Continue anyway' });
  expect(test).toHaveBeenCalledTimes(2);
});

it('leads from a blocked check to the protection helper', async () => {
  const { user } = open(['engine-blocked']);
  await toCheck(user);

  await press(user, 'Install protection helper');

  await step('What Moonreel needs');
  await waitFor(() =>
    expect(document.activeElement).toBe(screen.getByRole('heading', { level: 2, name: 'Site protection help' })),
  );
});

it('offers the import of the history, and leaves the setup behind once finished', async () => {
  const finish = vi.fn((_args: unknown) => ({ completed: true, notice_accepted: true, anicli_import_offered: true }));
  const { router, user } = open([], { setup_finish: finish });
  await toCheck(user);
  await screen.findByText('It works.');

  await press(user, 'Continue');

  await step('Your library');
  expect(screen.getByText(/Import 13 shows from your ani-cli history/)).toBeTruthy();
  await expectAccessible();

  await press(user, 'Import 13 shows');

  expect(await screen.findByText('Imported 13 shows.')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Back' })).toBeNull();
  expect(document.activeElement).toBe(button('Finish'));
  // Nothing is taken back, by Escape either.
  await user.keyboard('{Escape}');
  expect(screen.getByRole('heading', { level: 1, name: 'Your library' })).toBeTruthy();

  await user.click(button('Finish'));

  expect(await screen.findByRole('heading', { level: 1, name: 'Home' })).toBeTruthy();
  expect(router.state.location.pathname).toBe('/');
  expect(finish).toHaveBeenCalledExactlyOnceWith({ anicliOffered: true });
});

it('ends after the check where there is no history, and says why where it cannot', async () => {
  const finish = vi.fn((_args: unknown): unknown => Promise.reject({ code: 'storage.write_failed', retryable: true }));
  const { router, user } = open(['history-missing'], { setup_finish: finish });
  await toCheck(user);

  await press(user, 'Finish');

  expect(await screen.findByRole('alert')).toBeTruthy();
  expect(router.state.location.pathname).toBe('/setup');
  expect(button('Finish')).toBeTruthy();
  expect(finish.mock.calls[0][0]).toEqual({ anicliOffered: false });
});

it('says that the history cannot be read, and can be finished all the same', async () => {
  const { user } = open([], {
    history_import_anicli: () => Promise.reject({ code: 'library.history_unreadable', retryable: true }),
  });
  await toCheck(user);
  await screen.findByText('It works.');

  await press(user, 'Continue');

  await step('Your library');
  expect(await screen.findByRole('button', { name: 'Retry' })).toBeTruthy();
  await press(user, 'Finish');
  expect(await screen.findByRole('heading', { level: 1, name: 'Home' })).toBeTruthy();
});

/** Presses what was found with the keyboard, and waits until it is gone. */
async function pressAndSeeItGo(user: User, name: string | RegExp) {
  (await screen.findByRole('button', { name })).focus();
  await user.keyboard('{Enter}');
  await waitFor(() => expect(screen.queryByRole('button', { name })).toBeNull());
}

const title = () => screen.getByRole('heading', { level: 1 });
const { sh, sed, grep, curl } = systemCopiesFixture;
const withoutPlayer = { sh, sed, grep, curl };

it('keeps the focus in the step when Install missing goes and Continue cannot be pressed', async () => {
  const { user } = open([], {}, { system: withoutPlayer });
  await toTools(user);

  await pressAndSeeItGo(user, /^Install missing/);

  expect(button('Continue').hasAttribute('disabled')).toBe(true);
  await waitFor(() => expect(document.activeElement).toBe(title()));
});

it('keeps the focus in the step when a Retry of the list works', async () => {
  const away = { code: 'updates.manifest_unreachable', retryable: true };
  const scene: SetupScene = { offline: away, list: { state: 'unavailable', error: away } };
  const { user } = open([], {}, scene);
  await toTools(user);

  delete scene.offline;
  await pressAndSeeItGo(user, 'Retry');

  await waitFor(() => expect(document.activeElement).toBe(button('Continue')));
});

it('keeps the focus in the step when the history can be read after all', async () => {
  let reads = false;
  const { user } = open([], {
    history_import_anicli: () =>
      reads
        ? { found: false, file: '/home/user/ani-hsts', added: 0, updated: 0, unchanged: 0, episodes: 0, unreadable: [] }
        : Promise.reject({ code: 'library.history_unreadable', retryable: true }),
  });
  await toCheck(user);
  await screen.findByText('It works.');
  await press(user, 'Continue');
  await step('Your library');

  reads = true;
  await pressAndSeeItGo(user, 'Retry');

  await waitFor(() => expect(document.activeElement).toBe(button('Finish')));
});

it('names Install missing by what it installs while that runs, as the one gold button', async () => {
  const runs = (tool: 'yt_dlp' | 'ffmpeg') =>
    ({ tool, phase: 'downloading', received: 1, total: 2, error: null }) as const;
  const system = { ...withoutPlayer, mpv: systemCopiesFixture.mpv };
  const { user } = open([], {}, { system, installing: [runs('yt_dlp'), runs('ffmpeg')] });

  await toTools(user);

  expect(button('Install missing (96 MB)').getAttribute('aria-busy')).toBe('true');
  expect(button('Continue').className).not.toContain('bg-accent');
});

it('says in step 2 which tool of a row is there while another is missing', async () => {
  const system = { ...systemCopiesFixture };
  delete system.ffmpeg;
  const { user } = open([], {}, { system });

  await toTools(user);

  const row = screen.getByRole('heading', { level: 2, name: 'Download tools' }).closest('li') as HTMLElement;
  expect(within(row).getByText('Missing')).toBeTruthy();
  expect(within(row).getByText('yt-dlp 2026.12.12 found')).toBeTruthy();
  expect(within(row).getByText('Not found')).toBeTruthy();
  // The buttons are still named by the program alone.
  expect(within(row).getByRole('button', { name: 'Choose a file… yt-dlp' })).toBeTruthy();
});

const playerRow = () => screen.getByRole('heading', { level: 2, name: 'Video player' }).closest('li') as HTMLElement;

it('takes Syncplay alone for no player, since it plays through mpv or VLC', async () => {
  const system = { ...withoutPlayer, syncplay: { version: null, path: '/usr/bin/syncplay' } };
  const { user } = open([], {}, { system });

  await toTools(user);

  expect(within(playerRow()).getByText('Missing')).toBeTruthy();
  expect(button('Continue').hasAttribute('disabled')).toBe(true);
});

it('names the custom command that a play would use', async () => {
  const custom = { backend: 'custom', available: true, path: '/opt/play', version: null, reason: null };
  const { user } = open(
    [],
    { player_list_backends: () => [{ ...custom, control: false, used: true }] },
    { system: withoutPlayer },
  );

  await toTools(user);

  expect(within(playerRow()).getByText('Custom is used.')).toBeTruthy();
  expect(within(playerRow()).queryByText(/found/)).toBeNull();
  expect(button('Continue').hasAttribute('disabled')).toBe(false);
});

it('says in step 2 that the helper is switched off, and can switch it on', async () => {
  const { answers, player, pictures, engine, setup } = scenario(['setup-new']);
  installMocks(answers, player, pictures, engine, { ...setup, own: { curl_impersonate: '2.4.2' } });
  await commands.settings_set('engine.use_curl_impersonate', 'off');
  openApp('/');
  const user = userEvent.setup();
  await toTools(user);
  const row = screen.getByRole('heading', { level: 2, name: 'Site protection help' }).closest('li') as HTMLElement;
  expect(within(row).getAllByText('Switched off')).not.toHaveLength(0);
  expect(within(row).queryByRole('button', { name: /^Install/ })).toBeNull();

  await user.click(within(row).getByRole('switch', { name: 'Use it' }));

  await within(row).findByText('curl-impersonate 2.4.2 found');
  expect(within(row).getByRole('switch', { name: 'Use it' })).toBeTruthy();
});

it('has in step 2 the switch that keeps mpv from being found', async () => {
  const { answers, player, pictures, engine, setup } = scenario(['setup-new']);
  const system = { ...systemCopiesFixture };
  delete system.vlc;
  installMocks(answers, player, pictures, engine, { ...setup, system });
  await commands.settings_set('players.mpv_flatpak', true);
  openApp('/');
  const user = userEvent.setup();
  await toTools(user);
  expect(button('Continue').hasAttribute('disabled')).toBe(true);

  await user.click(screen.getByRole('switch', { name: 'Use the Flatpak of mpv' }));

  await waitFor(() => expect(button('Continue').hasAttribute('disabled')).toBe(false));
});

it.each([
  ['yt_dlp', false],
  ['ffmpeg', true],
] as const)('says that downloading is off without ffmpeg alone: %s missing', async (tool, isOff) => {
  const system = { ...systemCopiesFixture };
  delete system[tool];
  const { user } = open([], {}, { system });
  // What the step says of the tools is drawn once they are read.
  await toTools(user);

  expect(button(/^Install missing/)).toBeTruthy();
  expect(screen.queryByText('Without ffmpeg, downloading is off. Everything else works.') !== null).toBe(isOff);
});

it('says why "Install missing" failed, in place of the refusal of a file', async () => {
  const refused = () => Promise.reject({ code: 'setup.path_invalid', params: { tool: 'yt-dlp' }, retryable: false });
  const { user } = open(['tools-failed'], { setup_choose_path: refused });
  await toTools(user);
  await press(user, 'Choose a file… yt-dlp');
  await screen.findByText('That file is not a working yt-dlp.');

  await press(user, /^Install missing/);

  // The press is not the row's own, which would have put the refusal away by itself.
  await waitFor(() => expect(screen.queryByText('That file is not a working yt-dlp.')).toBeNull());
  expect(screen.getAllByText(/did not pass its integrity check/)).not.toHaveLength(0);
});
