// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
// The host's own list, so that the page and the host cannot drift apart.
import http from '../../../crates/common/src/http.rs?raw';
import type { HomeRowPlace } from '../../api/bindings/HomeRowPlace';
import type { Settings } from '../../api/bindings/Settings';
import { installMocks, type Answers } from '../../api/mocks';
import { backendsFixture, playingFixture } from '../../api/mocks/player';
import { settingsFixture } from '../../api/mocks/settings';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

/** What is on each page once its settings are there. */
const DRAWN = {
  general: () => screen.findByRole('switch', { name: 'Remember searches' }),
  playback: () => screen.findByRole('switch', { name: 'Show subtitles by default' }),
  players: () => screen.findByText('/usr/bin/mpv'),
  library: () => screen.findByRole('switch', { name: 'Add shows to Watching' }),
  privacy: () => screen.findByRole('table'),
  advanced: () => screen.findByRole('textbox', { name: 'Proxy' }),
  about: () => screen.findByRole('button', { name: 'Read the licence' }),
};
type Page = keyof typeof DRAWN;

/** The page, at a host with `stored` settings. */
async function open(page: Page, stored: Partial<Settings> = {}, more: Answers = {}) {
  let settings: Settings = { ...settingsFixture, ...stored };
  const written: [string, unknown][] = [];
  installMocks({
    settings_get_all: () => settings,
    settings_set: ({ key, value }) => {
      written.push([String(key), value]);
      settings = { ...settings, [String(key)]: value };
      return null;
    },
    ...more,
  });
  const router = openApp(`/settings/${page}`);
  await DRAWN[page]();
  return { router, written, user: userEvent.setup() };
}

const refuse = () => Promise.reject({ code: 'app.setting_invalid', retryable: false });
const checked = (name: string) => screen.getByRole('switch', { name }).getAttribute('aria-checked');

/** Picks `option` in the list named `name`. */
async function pick(user: ReturnType<typeof userEvent.setup>, name: string, option: string) {
  await user.click(screen.getByRole('combobox', { name }));
  await user.click(await screen.findByRole('option', { name: option }));
}

const BOTH = (Object.keys(DRAWN) as Page[]).flatMap((page) =>
  (['dark', 'light'] as const).map((theme) => [page, theme] as const),
);

// Contrast is not seen here: `npm run design:contrast` measures the pairs.
it.each(BOTH)('has an accessible %s page in the %s theme', async (page, theme) => {
  await open(page, { 'ui.theme': theme });

  expect(document.documentElement.dataset.theme).toBe(theme);
  await expectAccessible();
});

it('writes a change at once, and theme and text size show at once', async () => {
  const { written, user } = await open('general');

  await pick(user, 'Theme', 'Light');
  await waitFor(() => expect(document.documentElement.dataset.theme).toBe('light'));
  await pick(user, 'Text size', '150%');
  await waitFor(() => expect(document.documentElement.style.fontSize).toBe('150%'));
  await user.click(screen.getByRole('switch', { name: 'Remember searches' }));

  await waitFor(() => expect(checked('Remember searches')).toBe('false'));
  expect(written).toEqual([
    ['ui.theme', 'light'],
    ['ui.text_scale', 150],
    ['search.remember', false],
  ]);
});

it('moves a row of Home with its buttons, and the focus goes along', async () => {
  const { written, user } = await open('general', {
    'home.rows': [
      { row: 'popular', shown: true },
      { row: 'season', shown: false },
    ],
  });
  const button = (name: string) => screen.getByRole('button', { name });
  const last = () => (written.at(-1)?.[1] as HomeRowPlace[]).slice(0, 3);
  expect(checked('This season')).toBe('false');
  expect(button('Move Popular up')).toHaveProperty('disabled', true);

  await user.click(button('Move This season up'));
  await waitFor(() => expect(written).toHaveLength(1));
  expect(last()).toEqual([
    { row: 'season', shown: false },
    { row: 'popular', shown: true },
    { row: 'continue', shown: true },
  ]);
  // At the end the button that was pressed can do no more.
  await waitFor(() => expect(document.activeElement).toBe(button('Move This season down')));
  expect(screen.getByText('This season is now row 1 of 14')).toBeTruthy();

  await user.click(screen.getByRole('switch', { name: 'This season' }));
  await waitFor(() => expect(written).toHaveLength(2));
  expect(last()[0]).toEqual({ row: 'season', shown: true });
  // The whole list, so that what comes with an update later stands after it, and the three
  // rows that are not shown without an account keep their places.
  expect(written[1]![1]).toHaveLength(17);
});

it('follows the system while the theme is its own', async () => {
  let light = false;
  const listeners = new Set<() => void>();
  vi.spyOn(window, 'matchMedia').mockImplementation(
    (media) =>
      ({
        media,
        get matches() {
          return media.includes('light') && light;
        },
        addEventListener: (_: string, listener: () => void) => listeners.add(listener),
        removeEventListener: (_: string, listener: () => void) => listeners.delete(listener),
      }) as unknown as MediaQueryList,
  );
  await open('general', { 'ui.theme': 'system' });
  expect(document.documentElement.dataset.theme).toBe('dark');

  light = true;
  act(() => listeners.forEach((listener) => listener()));

  expect(document.documentElement.dataset.theme).toBe('light');
});

it('keeps the stored value and says why when a value is refused', async () => {
  const { user } = await open('general', {}, { settings_set: refuse });

  await user.click(screen.getByRole('switch', { name: 'Remember searches' }));

  const alert = await screen.findByRole('alert');
  expect(alert.textContent).toBe('That value is not allowed.');
  expect(checked('Remember searches')).toBe('true');
  const described = screen.getByRole('switch', { name: 'Remember searches' }).getAttribute('aria-describedby');
  expect(described).toContain(alert.id);
});

it('writes one change after the other, also from another page', async () => {
  const asked: unknown[] = [];
  let answer = () => {};
  const { user } = await open(
    'general',
    {},
    {
      settings_set: ({ value }) => {
        asked.push(value);
        return new Promise((resolve) => {
          answer = () => resolve(null);
        });
      },
    },
  );
  const remember = screen.getByRole('switch', { name: 'Remember searches' });
  await user.click(remember);
  // The control shows what was asked for while it is written.
  await waitFor(() => expect(remember.getAttribute('aria-checked')).toBe('false'));
  await user.click(screen.getByRole('link', { name: 'Library' }));
  await DRAWN.library();
  await user.click(screen.getByRole('switch', { name: 'Add shows to Watching' }));
  expect(asked).toEqual([false]);

  await act(async () => answer());
  await waitFor(() => expect(asked).toEqual([false, false]));
});

const full = () => Promise.reject({ code: 'storage.io', retryable: false });
const toasted = () => screen.getByRole('region', { name: 'Messages' }).textContent;

it('has a label only at the player that is missing and at the default one', async () => {
  await open('players', { 'playback.default_backend': 'mpv' });

  const row = (name: string) => screen.getAllByText(name)[0]!.closest('li')!.textContent;
  expect(row('VLC')).toBe('VLC/usr/bin/vlcVersion 3.0.21Use as default');
  expect(row('mpv')).toBe('mpv/usr/bin/mpvVersion 0.42.0Default');
  expect(row('Syncplay')).toBe('SyncplayNot foundUse as default');
});

it.each([
  ['a refused value', refuse, 'That value is not allowed.'],
  ['a write that fails', full, "Could not read or write Moonreel's data."],
])('tells of %s with a toast once its row is gone', async (_, answer, words) => {
  const { user } = await open('players', {}, { settings_set: answer });

  await user.type(screen.getByRole('textbox', { name: 'Name of your own player' }), 'x');
  // The field is left, and so written, by going to another page.
  await user.click(screen.getByRole('link', { name: 'Playback' }));

  await DRAWN.playback();
  // Once: the title and the words of one toast.
  await waitFor(() => expect(toasted().split(words)).toHaveLength(2));
});

it.each([
  ['a refused value', refuse, 'The first field has to name a program that can be run.'],
  ['a write that fails', full, "Could not read or write Moonreel's data."],
])('says in the toast what the row would, of %s', async (_, answer, words) => {
  const { user } = await open('players', { 'players.custom_command': ['vlc'] }, { settings_set: answer });

  await user.type(screen.getByRole('textbox', { name: 'Program' }), 'x');
  await user.click(screen.getByRole('link', { name: 'Playback' }));

  await DRAWN.playback();
  await waitFor(() => expect(toasted().split(words)).toHaveLength(2));
});

it('says in the toast why a chosen program was refused', async () => {
  let answer = () => {};
  const { user } = await open(
    'players',
    {},
    {
      settings_choose_path: () =>
        new Promise((_, reject) => {
          answer = () => reject({ code: 'app.setting_invalid', retryable: false });
        }),
    },
  );
  await user.click(screen.getByRole('button', { name: 'Choose… mpv program' }));
  await user.click(screen.getByRole('link', { name: 'Playback' }));
  await DRAWN.playback();

  await act(async () => answer());

  await waitFor(() => expect(toasted()).toContain('That file is not a player Moonreel can use.'));
});

it('tells of a refusal beside the row only, while the row is there', async () => {
  const { user } = await open('players', {}, { settings_set: refuse });

  await user.type(screen.getByRole('textbox', { name: 'Key to skip' }), 'x{Enter}');

  expect((await screen.findByRole('alert')).textContent).toBe('mpv has no key of that name.');
  expect(toasted()).toBe('');
});

it('tells nothing again when a page is left after its refusal was on screen', async () => {
  const { user } = await open('players', {}, { settings_set: refuse });
  await user.type(screen.getByRole('textbox', { name: 'Key to skip' }), 'x{Enter}');
  await screen.findByRole('alert');

  await user.click(screen.getByRole('link', { name: 'Playback' }));

  await DRAWN.playback();
  expect(toasted()).toBe('');
});

it('explains a write that failed for another reason as that', async () => {
  const { user } = await open('players', {}, { settings_set: full });

  await user.type(screen.getByRole('textbox', { name: 'Key to skip' }), 'x{Enter}');

  expect((await screen.findByRole('alert')).textContent).toBe("Could not read or write Moonreel's data.");
});

it('shows the volume a session stored as it ended, while the page is open', async () => {
  let volume = 100;
  await open('playback', {}, { settings_get_all: () => ({ ...settingsFixture, 'playback.volume': volume }) });
  const shown = () => screen.getByRole('slider', { name: 'Volume' }).getAttribute('aria-valuenow');
  expect(shown()).toBe('100');

  volume = 60;
  await act(() => emit('moonreel://player/state', { ...playingFixture, state: 'idle' }));

  await waitFor(() => expect(shown()).toBe('60'));
});

it('writes a typed value when the field is left, not at each key', async () => {
  const { written, user } = await open('players');
  const field = screen.getByRole('textbox', { name: 'Key to skip' });

  await user.clear(field);
  await user.type(field, 'n');
  expect(written).toEqual([]);
  await user.tab();

  await waitFor(() => expect(written).toEqual([['players.mpv_key_skip', 'n']]));
});

it('writes on Enter, and what is typed when the page is left', async () => {
  const { router, written, user } = await open('players');
  const name = () => screen.getByRole('textbox', { name: 'Name of your own player' });

  await user.clear(name());
  await user.type(name(), 'Mine{Enter}');
  await waitFor(() => expect(written).toEqual([['players.custom_name', 'Mine']]));
  await user.type(name(), ' too');
  await act(() => router.navigate('/settings/general'));

  await waitFor(() => expect(written.at(-1)).toEqual(['players.custom_name', 'Mine too']));
});

it('writes the arguments as a list, one field each, once the list is left', async () => {
  const { written, user } = await open('players');
  const add = () => user.click(screen.getByRole('button', { name: 'Add argument' }));

  await add();
  expect(document.activeElement).toBe(screen.getByRole('textbox', { name: 'Argument 1' }));
  await user.keyboard('--title=a b');
  await add();
  await user.keyboard('--fs');
  await add();
  expect(written).toEqual([]);
  await user.click(screen.getByRole('heading', { level: 2 }));

  await waitFor(() => expect(written).toEqual([['players.mpv_extra_args', ['--title=a b', '--fs']]]));
  await user.click(screen.getByRole('button', { name: 'Remove argument 1' }));
  await waitFor(() => expect(written.at(-1)).toEqual(['players.mpv_extra_args', ['--fs']]));
  expect(document.activeElement).toBe(screen.getByRole('textbox', { name: 'Argument 1' }));
});

it('goes back to the stored command when the host refuses one', async () => {
  const { user } = await open('players', { 'players.custom_command': ['vlc'] }, { settings_set: refuse });
  const program = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Program' });

  await user.type(program(), 'x');
  await user.tab();
  await user.tab();
  await user.tab();

  expect((await screen.findByRole('alert')).textContent).toBe('The first field has to name a program that can be run.');
  expect(program().value).toBe('vlc');
});

it.each([
  ['the button that adds', [], () => screen.getByRole('button', { name: 'Add argument' })],
  ['the last field left', ['--fs'], () => screen.getByRole('textbox', { name: 'Argument 1' })],
])('takes the focus to %s when a refused field goes', async (_, stored, left) => {
  const { user } = await open('players', { 'players.mpv_extra_args': stored }, { settings_set: refuse });

  await user.click(screen.getByRole('button', { name: 'Add argument' }));
  await user.keyboard('fs{Enter}');

  await screen.findByRole('alert');
  const added = () => screen.queryByRole('textbox', { name: `Argument ${stored.length + 1}` });
  await waitFor(() => expect(added()).toBeNull());
  expect(document.activeElement).toBe(left());
});

it('keeps the Enter that writes a list to itself', async () => {
  const { user } = await open('players');
  await user.click(screen.getByRole('button', { name: 'Add argument' }));

  // A refusal may move the focus to a button before the key is done with, which would press it.
  expect(fireEvent.keyDown(screen.getByRole('textbox', { name: 'Argument 1' }), { key: 'Enter' })).toBe(false);
});

it('leaves the focus where it went when a list is refused later', async () => {
  let answer = () => {};
  const { user } = await open(
    'players',
    {},
    {
      settings_set: () =>
        new Promise((_, reject) => {
          answer = () => reject({ code: 'app.setting_invalid', retryable: false });
        }),
    },
  );
  await user.click(screen.getByRole('button', { name: 'Add argument' }));
  await user.keyboard('fs{Enter}');
  const elsewhere = screen.getByRole('textbox', { name: 'Name of your own player' });
  await user.click(elsewhere);

  await act(async () => answer());

  await waitFor(() => expect(screen.queryByRole('textbox', { name: 'Argument 1' })).toBeNull());
  expect(document.activeElement).toBe(elsewhere);
});

it('keeps what is typed while another window has the focus', async () => {
  const { written, user } = await open('players');
  // The browser blurs the field then, and keeps it as the active element.
  const away = () => fireEvent.focusOut(document.activeElement as Element);

  await user.click(screen.getByRole('button', { name: 'Add argument' }));
  away();
  const added = screen.getByRole('textbox', { name: 'Argument 1' });
  expect(document.activeElement).toBe(added);

  await user.type(screen.getByRole('textbox', { name: 'Name of your own player' }), ' half');
  away();

  expect(screen.getByRole<HTMLInputElement>('textbox', { name: 'Name of your own player' }).value).toBe('Custom half');
  expect(written).toEqual([]);
});

it.each([
  ['Enter', (user: ReturnType<typeof userEvent.setup>) => user.keyboard('x{Enter}')],
  [
    'the removal of a field',
    (user: ReturnType<typeof userEvent.setup>) =>
      user.click(screen.getByRole('button', { name: 'Remove the program' })),
  ],
])('goes back to the stored command after %s, with the focus still in the list', async (_, change) => {
  const stored = ['catt', 'cast', '{url}'];
  const { user } = await open('players', { 'players.custom_command': stored }, { settings_set: refuse });
  const values = () =>
    within(screen.getByRole('group', { name: 'Your own command' }))
      .getAllByRole<HTMLInputElement>('textbox')
      .map((field) => field.value);

  await user.click(screen.getByRole('textbox', { name: 'Program' }));
  await change(user);

  await screen.findByRole('alert');
  await waitFor(() => expect(values()).toEqual(stored));
});

it('writes an open field before it quits on Ctrl+Q', async () => {
  const asked: string[] = [];
  let answer = () => {};
  const { user } = await open(
    'players',
    {},
    {
      app_quit: () => {
        asked.push('quit');
        return null;
      },
      settings_set: ({ value }) => {
        asked.push(String(value));
        return new Promise((resolve) => {
          answer = () => resolve(null);
        });
      },
    },
  );

  await user.type(screen.getByRole('textbox', { name: 'Name of your own player' }), ' too');
  await user.keyboard('{Control>}q{/Control}');

  await waitFor(() => expect(asked).toEqual(['Custom too']));
  await act(async () => answer());
  await waitFor(() => expect(asked).toEqual(['Custom too', 'quit']));

  // An argument, with the focus on the button beside it: the list has not been left.
  await user.click(screen.getByRole('button', { name: 'Add argument' }));
  await user.keyboard('--fs');
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Remove argument 1' }));
  await user.keyboard('{Control>}q{/Control}');

  await waitFor(() => expect(asked.at(-1)).toBe('--fs'));
  await act(async () => answer());
  await waitFor(() => expect(asked).toEqual(['Custom too', 'quit', '--fs', 'quit']));
});

it('names each remove button after its field, and the clear button after its row', async () => {
  await open('players', { 'players.custom_command': ['catt', 'cast', '{url}'] });
  const command = screen.getByRole('group', { name: 'Your own command' });
  const names = within(command)
    .getAllByRole('button', { name: /^Remove/ })
    .map((button) => button.getAttribute('aria-label'));
  expect(names).toEqual(['Remove the program', 'Remove argument 1', 'Remove argument 2']);

  await userEvent.click(screen.getByRole('link', { name: 'Privacy' }));
  const clear = await screen.findByRole('button', { name: 'Clear… History' });
  const described = clear.getAttribute('aria-describedby') ?? '';
  expect(document.getElementById(described)?.textContent).toMatch(/^Forget what was played/);
});

it('takes a program from the dialog of the host, and says when it is refused or gone', async () => {
  let refused = false;
  const chosen = vi.fn(() => (refused ? refuse() : null));
  const { user } = await open('players', { 'players.vlc_path': '/opt/vlc' }, { settings_choose_path: chosen });
  // What the host finds is not the chosen file.
  screen.getByText('The chosen program is not there or does not work. /opt/vlc');
  const choose = screen.getByRole('button', { name: 'Choose… mpv program' });

  // A dialog that is closed changes nothing.
  await user.click(choose);
  await waitFor(() => expect(chosen).toHaveBeenCalledOnce());
  expect(screen.queryByRole('alert')).toBeNull();
  refused = true;
  await user.click(choose);

  expect((await screen.findByRole('alert')).textContent).toBe('That file is not a player Moonreel can use.');
});

it('writes the other settings while the dialog for a program is open', async () => {
  const { written, user } = await open(
    'players',
    { 'players.mpv_path': '/usr/bin/mpv' },
    { settings_choose_path: () => new Promise(() => {}) },
  );
  await user.click(screen.getByRole('button', { name: 'Choose… mpv program' }));

  await user.type(screen.getByRole('textbox', { name: 'Name of your own player' }), ' too{Enter}');

  await waitFor(() => expect(written).toEqual([['players.custom_name', 'Custom too']]));
  expect(screen.getByRole<HTMLButtonElement>('button', { name: 'Use the one found' }).disabled).toBe(true);
});

it('goes back to the found program and keeps the focus on the row', async () => {
  const { written, user } = await open('players', { 'players.mpv_path': '/usr/bin/mpv' });

  await user.click(screen.getByRole('button', { name: 'Use the one found' }));

  await waitFor(() => expect(written).toEqual([['players.mpv_path', '']]));
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Choose… mpv program' }));
});

it('offers only the players that can be used, and names the one that stands in', async () => {
  const { user } = await open('playback', { 'playback.default_backend': 'syncplay' });
  await screen.findByText('Syncplay is not available. mpv is used instead.');

  await user.click(screen.getByRole('combobox', { name: 'Default player' }));

  await screen.findAllByRole('option');
  const option = (name: string) => screen.getByRole('option', { name }).getAttribute('aria-disabled');
  expect(option('Syncplay')).toBe('true');
  expect(option('VLC')).not.toBe('true');
});

it('says that no player was found', async () => {
  const none = backendsFixture.map((one) => ({ ...one, available: false, used: false, path: null }));
  await open('playback', {}, { player_list_backends: () => none });

  await screen.findByText('No video player was found.');
});

it('resets its own page only, at once where nothing is lost', async () => {
  const reset = vi.fn(() => null);
  const { user } = await open('players', {}, { settings_reset: reset });

  await user.click(screen.getByRole('button', { name: 'Reset this page' }));

  await waitFor(() => expect(reset).toHaveBeenCalledWith({ page: 'players' }));
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('asks before a reset loses arguments, and returns the focus', async () => {
  const reset = vi.fn(() => null);
  const { user } = await open('players', { 'players.mpv_extra_args': ['--fs'] }, { settings_reset: reset });
  const button = () => screen.getByRole('button', { name: 'Reset this page' });

  await user.click(button());
  const dialog = await screen.findByRole('dialog', { name: 'Reset this page?' });
  await waitFor(() => expect(document.activeElement).toBe(within(dialog).getByRole('button', { name: 'Cancel' })));
  await user.click(within(dialog).getByRole('button', { name: 'Cancel' }));
  expect(reset).not.toHaveBeenCalled();
  await waitFor(() => expect(document.activeElement).toBe(button()));

  await user.click(button());
  await user.click(await screen.findByRole('button', { name: 'Reset' }));

  await waitFor(() => expect(reset).toHaveBeenCalledWith({ page: 'players' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(button()));
});

it('offers no reset where there is nothing to reset', async () => {
  await open('privacy');

  expect(screen.queryByRole('button', { name: 'Reset this page' })).toBeNull();
});

/** The names in the list the constant `name` of `http.rs` holds. */
function hostsOf(name: string): string[] {
  const list = new RegExp(`const ${name}: &\\[&str\\] = &\\[([^\\]]*)\\]`).exec(http)?.[1] ?? '';
  return [...list.matchAll(/"([^"]+)"/g)].map((match) => match[1] as string);
}

it('names exactly the hosts the host allows, and no other', async () => {
  await open('privacy');

  const rows = within(screen.getByRole('table')).getAllByRole('rowheader');
  const named = rows.flatMap((row) => [...row.querySelectorAll('span')].map((host) => host.textContent));
  const requested = hostsOf('ALLOWED_HOSTS');
  const opened = hostsOf('BROWSER_HOSTS');
  expect(requested.length).toBeGreaterThan(5);
  expect(opened.length).toBeGreaterThan(0);
  expect(named.sort()).toEqual([...requested, ...opened].sort());
});

it.each([
  ['home', '/', 'Home'],
  ['watchlist', '/watchlist', 'My List'],
] as const)('starts on %s', async (screenName, path, name) => {
  installMocks({ settings_get_all: () => ({ ...settingsFixture, 'ui.start_screen': screenName }) });
  const router = openApp('/');

  await screen.findByRole('heading', { level: 1, name });

  expect(router.state.location.pathname).toBe(path);
});

it('names the page it opens to the focus, and leaves the screen’s heading to the way in', async () => {
  const { router, user } = await open('general');

  screen.getByRole('link', { name: 'Playback' }).focus();
  await user.keyboard('{Enter}');
  await DRAWN.playback();

  const heading = screen.getByRole('heading', { level: 2, name: 'Playback' });
  expect(document.activeElement).toBe(heading);
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Reset this page' }));

  await act(() => router.navigate('/history'));
  await act(() => router.navigate('/settings'));
  await DRAWN.library();
  expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1, name: 'Settings' }));
});
