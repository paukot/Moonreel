// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { commands } from '../../api/commands';
import { installMocks, type Answers } from '../../api/mocks';
import { downloadsMock } from '../../api/mocks/downloads';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { settingsFixture } from '../../api/mocks/settings';
import { systemCopiesFixture, type SetupScene } from '../../api/mocks/setup';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(clearMocks);

const row = (name: string) => screen.getByRole('heading', { level: 3, name }).closest('li') as HTMLElement;
const button = (name: string) => screen.getByRole('button', { name });
const none = (name: RegExp) => expect(screen.queryByRole('button', { name })).toBeNull();

/** The page, once its rows are there. */
async function open(names: ScenarioName[] = [], more: Answers = {}, scene: SetupScene = {}) {
  const { answers, player, pictures, engine, setup } = scenario(names);
  // The object of the test itself, so that it can change what the mock reads later.
  installMocks({ ...answers, ...more }, player, pictures, engine, Object.assign(scene, { ...setup, ...scene }));
  openApp('/settings/tools');
  await screen.findByRole('heading', { level: 3, name: 'Video player' });
  return userEvent.setup();
}

it('lists every tool with where it is and offers nothing to do for one that is there', async () => {
  await open();

  const player = row('Video player');
  expect(within(player).getByText('/usr/bin/mpv')).toBeTruthy();
  expect(within(player).getByText('Version 0.42.0')).toBeTruthy();
  expect(within(row('Shell')).getByText('/usr/bin/sed')).toBeTruthy();
  // The one that is not there does not make the row wrong: only what is not ready is marked.
  expect(within(player).getByText('Video player: Ready')).toBeTruthy();
  expect(within(player).queryByText('Missing')).toBeNull();
  expect(within(player).getByText('Not found')).toBeTruthy();
  // Only the optional helper is not there.
  expect(screen.getAllByRole('button', { name: /^Install/ })).toEqual([button('Install (11 MB) curl-impersonate')]);
  none(/^Remove/);
  await expectAccessible();
});

it('installs a tool and then says that Moonreel installed it', async () => {
  const user = await open(['tools-missing']);

  await user.click(button('Install (42 MB) yt-dlp'));

  const downloads = row('Download tools');
  await within(downloads).findByText('Installed by Moonreel');
  expect(within(downloads).queryByRole('button', { name: /^Install.*yt-dlp/ })).toBeNull();
  expect(button('Remove yt-dlp')).toBeTruthy();
  // The button that was pressed is gone.
  expect(document.activeElement?.textContent).toBe('yt-dlp');
});

it('says why an installation failed, with a way to try again', async () => {
  const user = await open(['tools-failed']);

  await user.click(button('Install (42 MB) yt-dlp'));

  const alert = await within(row('Download tools')).findByRole('alert');
  expect(alert.textContent).toBe('The downloaded yt-dlp did not pass its integrity check and was deleted.');
  expect(button('Retry yt-dlp')).toBeTruthy();
  await expectAccessible();
});

it('shows what is being installed, with a way to stop it', async () => {
  const user = await open(['tools-installing']);
  const downloads = row('Download tools');

  expect(within(downloads).getByRole('progressbar', { name: 'Installing yt-dlp' })).toBeTruthy();
  expect(within(downloads).getByText('Downloading 18 MB of 42 MB')).toBeTruthy();
  expect(within(downloads).getByText('Unpacking')).toBeTruthy();

  await user.click(button('Cancel yt-dlp'));

  await waitFor(() => expect(button('Install (42 MB) yt-dlp')).toBeTruthy());
  expect(within(downloads).queryByRole('alert')).toBeNull();
});

it('offers no download and asks for no list in a build that trusts none', async () => {
  const load = vi.fn(() => null);
  await open(['tools-nolist'], { setup_load_list: load });

  expect(screen.getByText(/cannot install tools itself/)).toBeTruthy();
  none(/^Install/);
  expect(screen.getByText('sudo pacman -S --needed mpv yt-dlp ffmpeg')).toBeTruthy();
  expect(button('Choose a file… yt-dlp')).toBeTruthy();
  expect(load).not.toHaveBeenCalled();
  await expectAccessible();
});

it('says that the list could not be loaded, and asks again when told', async () => {
  const load = vi.fn(() => Promise.reject({ code: 'updates.manifest_unreachable', retryable: true }));
  const user = await open(['tools-offline'], { setup_load_list: load });

  expect(screen.getByText('Install the programs yourself, or choose their files.')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Choose a file… ffmpeg' })).toBeTruthy();
  none(/^Install/);
  expect(load).not.toHaveBeenCalled();
  await user.click(button('Retry'));

  await waitFor(() => expect(load).toHaveBeenCalledOnce());
  // It is still away, and still said.
  expect(button('Retry')).toBeTruthy();
});

it('keeps the focus on the page when a Retry of the list works', async () => {
  const away = { code: 'updates.manifest_unreachable', retryable: true };
  const scene: SetupScene = { offline: away, list: { state: 'unavailable', error: away } };
  const user = await open([], {}, scene);

  delete scene.offline;
  button('Retry').focus();
  await user.keyboard('{Enter}');

  await waitFor(() => expect(screen.queryByRole('button', { name: 'Retry' })).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(button('Check again')));
});

it('waits for a list that is on its way', async () => {
  await open(['tools-missing'], {}, { list: { state: 'loading' } });

  // The mock gets it when asked, as the host does for one that waits.
  await screen.findByRole('button', { name: 'Install (42 MB) yt-dlp' });
});

it('asks before it removes a copy of its own, and then the tool is missing', async () => {
  // Nothing is downloading, which would keep the tool.
  const idle = downloadsMock([], { files: [] });
  const user = await open([], idle, { system: {}, own: { yt_dlp: '2026.12.12' } });

  await user.click(button('Remove yt-dlp'));
  const dialog = await screen.findByRole('dialog', { name: "Remove Moonreel's copy of yt-dlp?" });
  await expectAccessible();
  await user.click(within(dialog).getByRole('button', { name: 'Remove' }));

  await screen.findByRole('button', { name: 'Install (42 MB) yt-dlp' });
  expect(screen.queryByRole('button', { name: 'Remove yt-dlp' })).toBeNull();
});

it('says why a copy could not be removed', async () => {
  const refused = () => Promise.reject({ code: 'setup.in_use', params: { tool: 'yt-dlp' }, retryable: false });
  const user = await open([], { setup_remove: refused }, { own: { yt_dlp: '2026.12.12' } });

  await user.click(button('Remove yt-dlp'));
  await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Remove' }));

  await within(row('Download tools')).findByText('Pause the downloads first, then remove yt-dlp.');
});

it('offers an update of its own copy', async () => {
  const user = await open([], {}, { system: {}, own: { yt_dlp: '2026.9.1' } });

  expect(screen.getByText('Update available')).toBeTruthy();
  await user.click(button('Update to 2026.12.12 (42 MB) yt-dlp'));

  await waitFor(() => expect(screen.queryByText('Update available')).toBeNull());
});

it('uses a chosen file and forgets it again', async () => {
  const user = await open(['tools-missing']);

  await user.click(button('Choose a file… mpv'));

  await screen.findByText('/opt/tools/mpv');
  await user.click(button('Forget the chosen file mpv'));
  await waitFor(() => expect(screen.queryByText('/opt/tools/mpv')).toBeNull());
  // What had the focus is gone.
  expect(document.activeElement).not.toBe(document.body);
});

it('says why a chosen file is refused', async () => {
  const refused = () => Promise.reject({ code: 'setup.path_invalid', params: { tool: 'ffmpeg' }, retryable: false });
  const user = await open(['tools-missing'], { setup_choose_path: refused });

  await user.click(button('Choose a file… ffmpeg'));

  const downloads = row('Download tools');
  await within(downloads).findByText('That file is not a working ffmpeg.');
  // No installation has failed, so there is nothing to try again: the button still says what it
  // downloads.
  none(/^Retry/);
  expect(button('Install (55 MB) ffmpeg')).toBeTruthy();

  await user.click(button('Install (55 MB) ffmpeg'));

  await within(downloads).findByText('Installed by Moonreel');
  expect(within(downloads).queryByRole('alert')).toBeNull();
});

const refusedFile = () => Promise.reject({ code: 'setup.path_invalid', params: { tool: 'yt-dlp' }, retryable: false });

it('offers no Retry beside the refusal of a file, after an installation that failed', async () => {
  const user = await open(['tools-failed'], { setup_choose_path: refusedFile });
  await user.click(button('Install (42 MB) yt-dlp'));
  await screen.findByText('The downloaded yt-dlp did not pass its integrity check and was deleted.');

  await user.click(button('Choose a file… yt-dlp'));

  await screen.findByText('That file is not a working yt-dlp.');
  // What would be tried again is the file, and this button does not ask for one.
  none(/^Retry/);
  expect(button('Install (42 MB) yt-dlp')).toBeTruthy();
});

it('drops the refusal of a file once the tool is there', async () => {
  const system: NonNullable<SetupScene['system']> = {};
  const user = await open([], { setup_choose_path: refusedFile }, { system });
  await user.click(button('Choose a file… yt-dlp'));
  await screen.findByText('That file is not a working yt-dlp.');

  // With the package manager, meanwhile.
  system.yt_dlp = { version: '2026.12.12', path: '/usr/bin/yt-dlp' };
  await user.click(button('Check again'));

  await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
});

it('does not offer to try an incomplete removal again by installing', async () => {
  const own: NonNullable<SetupScene['own']> = { yt_dlp: '2026.12.12' };
  // The host lets the copy go and then says that some of it stayed.
  const left = () => {
    delete own.yt_dlp;
    return Promise.reject({ code: 'setup.files_left', params: { tool: 'yt-dlp' }, retryable: false });
  };
  const user = await open([], { ...downloadsMock([], { files: [] }), setup_remove: left }, { system: {}, own });

  await user.click(button('Remove yt-dlp'));
  await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Remove' }));

  await screen.findByRole('button', { name: 'Install (42 MB) yt-dlp' });
  await within(row('Download tools')).findByText(/some of its files could not be deleted/);
  none(/^Retry/);
});

it('says beside a switched off helper that a copy of the system stays in use', async () => {
  const set = vi.fn();
  let off = false;
  const settings = () => ({ ...settingsFixture, 'engine.use_curl_impersonate': off ? 'off' : 'auto' });
  const user = await open(
    [],
    {
      settings_get_all: settings,
      settings_set: (args) => {
        set(args);
        off = args.value === 'off';
        return null;
      },
    },
    { system: {}, own: { curl_impersonate: '2.4.2' } },
  );
  const toggle = screen.getByRole('switch', { name: 'Use it' });
  expect(toggle.getAttribute('aria-checked')).toBe('true');

  await user.click(toggle);

  await waitFor(() => expect(toggle.getAttribute('aria-checked')).toBe('false'));
  expect(set).toHaveBeenCalledWith({ key: 'engine.use_curl_impersonate', value: 'off' });
  expect(screen.getByText(/A copy of your system stays in use/)).toBeTruthy();
});

it('keeps Retry and the focus while the players are asked for again', async () => {
  let asks = 0;
  let fail = () => {};
  // Fails at once the first time, and the second time when told to.
  const players = () =>
    new Promise((_, reject) => {
      fail = () => reject({ code: 'storage.io', retryable: false });
      if (++asks === 1) fail();
    });
  const { answers } = scenario([]);
  installMocks({ ...answers, player_list_backends: players });
  const user = userEvent.setup();
  openApp('/settings/tools');

  const retry = await screen.findByRole('button', { name: 'Retry' });
  await user.click(retry);
  await waitFor(() => expect(asks).toBe(2));

  expect(screen.getByRole('button', { name: /Retry/ })).toBe(retry);
  expect(document.activeElement).toBe(retry);
  await act(async () => fail());
  expect(document.activeElement).toBe(retry);
});

it('looks for every program again when told to', async () => {
  const looked = vi.fn();
  const { answers } = scenario([]);
  installMocks(answers);
  const user = userEvent.setup();
  openApp('/settings/tools');
  await screen.findByRole('heading', { level: 3, name: 'Video player' });
  const internals = window as unknown as { __TAURI_INTERNALS__: { invoke: (...args: unknown[]) => unknown } };
  const invoke = internals.__TAURI_INTERNALS__.invoke;
  internals.__TAURI_INTERNALS__.invoke = (...args) => {
    looked(args[0], args[1]);
    return invoke(...args);
  };

  await user.click(button('Check again'));

  await waitFor(() => expect(looked).toHaveBeenCalledWith('setup_status', { refresh: true }));
});

it('gives the command of the Flatpak on a system whose root is read-only', async () => {
  await open([], {}, { system: {}, image_based: true, command: null });

  expect(screen.getByText('flatpak install flathub io.mpv.Mpv')).toBeTruthy();
});

const NO_VLC = { ...systemCopiesFixture };
delete NO_VLC.vlc;
const TOO_OLD = { ...NO_VLC, mpv: { version: '0.34.1', path: '/usr/bin/mpv', too_old: true as const } };

it('gives for an mpv that is too old the command of the Flatpak, which a package cannot replace', async () => {
  await open([], {}, { system: TOO_OLD });

  expect(screen.getByText('flatpak install flathub io.mpv.Mpv')).toBeTruthy();
  expect(screen.queryByText(/pacman/)).toBeNull();
});

it('gives the switch and the command where a Flatpak of mpv is asked for and none is there', async () => {
  const { answers, player, pictures, engine } = scenario([]);
  installMocks(answers, player, pictures, engine, { system: NO_VLC });
  await commands.settings_set('players.mpv_flatpak', true);
  openApp('/settings/tools');
  const user = userEvent.setup();
  await screen.findByRole('heading', { level: 3, name: 'Video player' });

  expect(screen.getByText('flatpak install flathub io.mpv.Mpv')).toBeTruthy();
  expect(screen.queryByText(/pacman/)).toBeNull();
  const asked = within(row('Video player')).getByRole('switch', { name: 'Use the Flatpak of mpv' });
  expect(asked.getAttribute('aria-checked')).toBe('true');

  await user.click(asked);

  // The one of the system is found again, and the switch stays to be turned back.
  await within(row('Video player')).findByText('/usr/bin/mpv');
  expect(screen.queryByText('flatpak install flathub io.mpv.Mpv')).toBeNull();
  expect(within(row('Video player')).getByRole('switch', { name: 'Use the Flatpak of mpv' })).toBeTruthy();
});

it('offers no update of its own copy where the one of the system is used', async () => {
  await open([], {}, { own: { yt_dlp: '2026.1.1' } });

  const downloads = within(row('Download tools'));
  expect(downloads.getByText("Moonreel's copy, version 2026.1.1, is not used.")).toBeTruthy();
  expect(downloads.queryByText('Update available')).toBeNull();
  none(/^Update to/);
  expect(button('Remove yt-dlp')).toBeTruthy();
});

it('copies the command from the keyboard, and says that it did', async () => {
  const user = await open(['tools-nolist']);

  button('Copy').focus();
  await user.keyboard('{Enter}');

  expect(await screen.findAllByText('Command copied')).not.toHaveLength(0);
  expect(await navigator.clipboard.readText()).toBe('sudo pacman -S --needed mpv yt-dlp ffmpeg');
});

it('says that the command could not be copied', async () => {
  const user = await open(['tools-nolist']);
  vi.spyOn(navigator.clipboard, 'writeText').mockRejectedValueOnce(new Error('denied'));

  await user.click(button('Copy'));

  expect(await screen.findAllByText('The command could not be copied.')).not.toHaveLength(0);
});

it('says nothing of downloads or of installing where nothing is downloaded and nothing is missing', async () => {
  await open([], {}, { list: { state: 'untrusted' } });

  expect(screen.getByText('This version of Moonreel cannot install tools itself.')).toBeTruthy();
  expect(screen.queryByText(/release pages/)).toBeNull();
  expect(screen.queryByText(/choose their files/)).toBeNull();
});
