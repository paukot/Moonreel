// SPDX-License-Identifier: GPL-3.0-or-later
// The app as a whole: what the shell shows, where it goes and what it tells the host.
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import i18next from 'i18next';
import { afterEach, expect, it, vi } from 'vitest';
import changelog from 'virtual:changelog';
import { pseudo, pseudoText } from '../../scripts/i18n-pseudo.mjs';
import { installMocks, type Answers } from '../api/mocks';
import { recentSearchesFixture } from '../api/mocks/library';
import { playingFixture } from '../api/mocks/player';
import { catalogFixture, continueFixture, homeShowFixture, listingsFixture } from '../api/mocks/catalog';
import { enginePacksFixture, engineStatusFixture, episodesFixture, searchFixture } from '../api/mocks/engine';
import { settingsFixture } from '../api/mocks/settings';
import { systemCopiesFixture } from '../api/mocks/setup';
import { opening } from '../features/home/opening';
import { TOOL_NAMES } from '../features/setup/tools';
import { anicliFixture } from '../api/mocks/library';
import { backendsFixture } from '../api/mocks/player';
import languages from '../locales/languages.json';
import { openApp } from '../test/app';
import { expectAccessible } from '../test/axe';

afterEach(async () => {
  clearMocks();
  await i18next.changeLanguage('en');
  delete document.documentElement.dataset.theme;
  delete document.documentElement.dataset.motion;
});

const bootstrap = (more: object = {}) => ({
  version: '1.0.0',
  install_kind: 'appimage',
  repository: 'https://github.com/paukot/Moonreel',
  settings: settingsFixture,
  setup: { completed: true, notice_accepted: true, anicli_import_offered: true },
  ...more,
});
const heading = (name: string) => screen.findByRole('heading', { level: 1, name });
const search = () => screen.getByRole('combobox', { name: 'Search' });

const SCREENS = [
  ['/', 'Home'],
  ['/search', 'Search'],
  ['/search?q=lantern', 'Results for “lantern”'],
  ['/show/1', 'The Lantern Keeper'],
  ['/show/local/7', 'Paper Harbour'],
  ['/watchlist', 'Watchlist'],
  ['/downloads/queue', 'Downloads'],
  ['/downloads/library', 'Downloads'],
  ['/history', 'History'],
  ['/settings/general', 'Settings'],
  ['/settings/playback', 'Settings'],
  ['/settings/players', 'Settings'],
  ['/settings/downloads', 'Settings'],
  ['/settings/library', 'Settings'],
  ['/settings/engine', 'Settings'],
  ['/settings/advanced', 'Settings'],
  ['/settings/tools', 'Settings'],
  ['/settings/privacy', 'Settings'],
  ['/settings/about', 'Settings'],
  ['/watch', 'Player'],
] as const;

it.each(SCREENS)('shows an accessible screen at %s', async (path, name) => {
  installMocks();

  openApp(path);

  await heading(name);
  await expectAccessible();
});

it('leads from an unknown address to home', async () => {
  installMocks();
  const router = openApp('/no/such/page');

  await heading('Home');
  expect(router.state.location.pathname).toBe('/');
});

it.each(['/setup', '/watch'])('has no navigation or search field at %s', async (path) => {
  const completed = path !== '/setup';
  installMocks({
    app_bootstrap: () =>
      bootstrap({ setup: { completed, notice_accepted: completed, anicli_import_offered: completed } }),
  });
  openApp(path);

  await screen.findByRole('heading', { level: 1 });
  expect(screen.queryByRole('navigation')).toBeNull();
  // The setup has a list of languages, which is no search field.
  expect(screen.queryByRole('combobox', { name: 'Search' })).toBeNull();
});

const messages = import.meta.glob<{ default: object }>(['../locales/en/*.json', '!../locales/en/_notes.json'], {
  eager: true,
});

// What the source says is shown as it is. The "x" is Base UI's, in a progress bar.
const DATA = new Set([
  ...searchFixture.map((show) => show.title),
  ...episodesFixture,
  ...recentSearchesFixture,
  ...(({ title_native, synopsis, genres, relations }) => [
    title_native!,
    synopsis!,
    opening(synopsis!),
    ...genres,
    ...relations.map((related) => related.title_english!),
  ])(catalogFixture({ anilist: 1 }).info!),
  ...playingFixture.qualities,
  'x',
  // Paths and addresses, and a player's name as the user wrote it.
  ...backendsFixture.flatMap((one) => (one.path ? [one.path] : [])),
  settingsFixture['players.custom_name'],
  ...languages.map((language) => language.name),
  'TAB',
  'Shift+n',
  'ESC',
  // Titles as the history file has them.
  ...anicliFixture.skipped.map((one) => one.title),
  'graphql.anilist.co',
  // The notice of the first run lists the hosts of a purpose in one line.
  'myanimelist.net, api.myanimelist.net',
  'github.com, raw.githubusercontent.com, codeload.github.com, objects.githubusercontent.com, release-assets.githubusercontent.com',
  's4.anilist.co',
  'api.aniskip.com',
  'myanimelist.net',
  'api.myanimelist.net',
  'kitsu.app',
  'anilist.co',
  'github.com',
  'raw.githubusercontent.com',
  'codeload.github.com',
  'objects.githubusercontent.com',
  'release-assets.githubusercontent.com',
  ...continueFixture().map((card) => card.show.title),
  // The changelog is English, and its days are written by `Intl`.
  ...changelog.flatMap((entry) => [
    ...entry.intro,
    ...entry.sections.flatMap((section) => section.points),
    new Intl.DateTimeFormat('en-XA', { dateStyle: 'long', timeZone: 'UTC' }).format(
      new Date(`${entry.date}T00:00:00Z`),
    ),
  ]),
  // What the mock's lists and history are of.
  ...[31, 32, 33, 34].map((id) => homeShowFixture(id).title),
  // The engine: its versions and the programs it uses.
  ...enginePacksFixture.packs.flatMap((pack) => [pack.id, pack.ani_cli_version]),
  `${engineStatusFixture.shell} · ${engineStatusFixture.curl}`,
  // The programs: their own names, where they are and the command that installs them.
  ...Object.values(TOOL_NAMES),
  ...Object.values(systemCopiesFixture).map((copy) => copy.path),
  'sudo pacman -S --needed mpv yt-dlp ffmpeg',
  // Where the downloads of the mock are.
  settingsFixture['downloads.folder'],
  ...[listingsFixture().season, listingsFixture().trending].flatMap((list) =>
    list.shows.map((show) => show.title_english!),
  ),
  // Days of the week are written by `Intl`.
  ...Array.from({ length: 7 }, (_, day) =>
    new Intl.DateTimeFormat('en-XA', { weekday: 'short' }).format(new Date(2024, 0, day + 1)),
  ),
]);

/** Numbers, sizes, times of a video or of a day, and the day itself, are written by `Intl`. */
const BY_INTL =
  /^(\d+|\d{1,3}%|\d+(\.\d)? [kMG]B(\/s)?|\d+(\.\d)? seconds|\d{1,2}:\d\d(\s[AP]M)?|(Mon|Tues|Wednes|Thurs|Fri|Satur|Sun)day, [A-Z][a-z]+ \d{1,2}(, \d{4})?)$/;

/** Every text a person can see or hear that does not come out of the pseudo-locale. */
function untranslated() {
  const texts: string[] = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) texts.push(walker.currentNode.textContent ?? '');
  for (const attribute of ['aria-label', 'title', 'placeholder', 'alt']) {
    for (const node of document.body.querySelectorAll(`[${attribute}]`)) texts.push(node.getAttribute(attribute) ?? '');
  }
  return texts
    .map((text) => text.trim())
    .filter((text) => text !== '' && !text.startsWith('[') && !DATA.has(text) && !BY_INTL.test(text));
}

/** Switches to a pseudo-locale made of the English files, and puts a host in place. */
function installPseudo(answers: Answers = {}) {
  for (const [file, { default: tree }] of Object.entries(messages)) {
    const namespace = file.slice(file.lastIndexOf('/') + 1, -'.json'.length);
    i18next.addResourceBundle('en-XA', namespace, pseudo(tree), true, true);
  }
  installMocks({ settings_get_all: () => ({ ...settingsFixture, 'ui.language': 'en-XA' }), ...answers });
}

it('draws every text of the player from the locale files', async () => {
  installPseudo({ player_state: () => null });
  const user = userEvent.setup();
  openApp('/show/1');
  // The episode that was left in the middle asks where to start.
  await user.click((await screen.findAllByRole('button', { name: /00:42/ }))[0]);
  await screen.findByRole('dialog');
  expect(untranslated()).toEqual([]);

  await user.keyboard('{Escape}');
  await act(() => emit('moonreel://player/state', playingFixture));
  // The bar is the last region: the toasts have one of their own.
  const more = await screen.findAllByRole('button', { name: /^\[Móré/ });
  await user.click(more[more.length - 1]);
  await screen.findByRole('dialog');

  expect(untranslated()).toEqual([]);
});

it('draws every text of the storage screen from the locale files', async () => {
  installPseudo({
    app_bootstrap: () =>
      bootstrap({ storage_error: { code: 'storage.corrupt', retryable: false }, backup_date: 1_790_000_000 }),
  });
  const user = userEvent.setup();
  openApp('/');
  await screen.findByRole('button', { name: /^\[Réštóré/ });
  expect(untranslated()).toEqual([]);

  await user.click(screen.getByRole('button', { name: /^\[Réštóré/ }));
  await screen.findByRole('dialog');

  expect(untranslated()).toEqual([]);
});

it('draws every text of the setup from the locale files', async () => {
  let record = { completed: false, notice_accepted: false, anicli_import_offered: false };
  installPseudo({
    app_bootstrap: () => bootstrap({ setup: record }),
    setup_accept_notice: () => (record = { ...record, notice_accepted: true }),
  });
  const user = userEvent.setup();
  openApp('/');
  const press = async (name: string) => user.click(await screen.findByRole('button', { name: pseudoText(name) }));
  const step = (name: string) => screen.findByRole('heading', { level: 1, name: pseudoText(name) });

  await press('What does this mean?');
  await screen.findByRole('dialog');
  expect(untranslated()).toEqual([]);
  await user.keyboard('{Escape}');
  await user.click(screen.getByRole('checkbox'));
  await press('Continue');

  await screen.findByRole('heading', { level: 2, name: pseudoText('Video player') });
  expect(untranslated()).toEqual([]);
  await press('Continue');

  await screen.findByText(pseudoText('It works.'));
  expect(untranslated()).toEqual([]);
  await press('Continue');

  await step('Your library');
  await screen.findByRole('button', { name: /13/ });
  expect(untranslated()).toEqual([]);
});

it.each(SCREENS)('draws every text at %s from the locale files', async (path) => {
  installPseudo({
    app_bootstrap: () => bootstrap({ storage_error: { code: 'storage.newer_schema', retryable: false } }),
  });

  openApp(path);

  await waitFor(() => {
    const title = screen.getByRole('heading', { level: 1 }).textContent ?? '';
    expect(title.startsWith('[') || DATA.has(title)).toBe(true);
  });
  // The episodes arrive after the title.
  if (path.startsWith('/show')) await screen.findAllByText(/^\[É.*2\.5/);
  if (path !== '/watch') await screen.findByRole('alert');
  if (path === '/settings/engine') await screen.findByText(enginePacksFixture.packs[1].id);
  if (path === '/settings/tools') await screen.findByText('/usr/bin/mpv');
  // The list and the button of the licence arrive after the page.
  if (path === '/settings/about') await screen.findByRole('button', { name: /^\[.*\b3\b/ });
  expect(untranslated()).toEqual([]);
});

it('says in a banner that newer data cannot be changed, with nothing to dismiss', async () => {
  installMocks({
    app_bootstrap: () => bootstrap({ storage_error: { code: 'storage.newer_schema', retryable: false } }),
  });
  openApp();

  const banner = await screen.findByRole('alert');

  expect(banner.textContent?.trim()).toBe('This data was written by a newer Moonreel.');
  expect(banner.querySelector('button')).toBeNull();
});

it('shows in the banner that the host did not answer', async () => {
  installMocks({ app_bootstrap: () => Promise.reject({ code: 'app.internal', retryable: false }) });
  openApp();

  expect((await screen.findByRole('alert')).textContent?.trim()).toBe('Something went wrong inside Moonreel.');
});

it('shows a toast that the host raises', async () => {
  installMocks();
  openApp();
  await heading('Search');

  await act(() => emit('moonreel://notify/toast', { code: 'app.internal', level: 'warning' }));

  expect(await screen.findAllByText('Something went wrong inside Moonreel.')).not.toEqual([]);
});

it('has words for a toast that is not an error', async () => {
  installMocks();
  openApp();
  await heading('Search');

  await act(() => emit('moonreel://notify/toast', { code: 'player.progress_not_saved', level: 'warning' }));

  expect(await screen.findAllByText('Progress not saved')).not.toEqual([]);
});

it('gives the host its texts once the language is known', async () => {
  const sent = vi.fn(() => null);
  installMocks({ app_set_host_strings: sent });
  openApp();

  // As they are written: the host fills the placeholders.
  const map = {
    'host.mpv.next_countdown': expect.stringContaining('{{seconds}}') as string,
    'host.dialog.export': 'Export library',
    'host.dialog.import': 'Import library',
    'host.dialog.library_file': 'Moonreel library',
    'host.dialog.all_files': 'All files',
    'host.dialog.program': 'Choose the player program',
    'host.dialog.yt_dlp': 'Choose the yt-dlp program',
    'host.dialog.ffmpeg': 'Choose the ffmpeg program',
    'host.dialog.curl_impersonate': 'Choose the curl-impersonate program',
    'host.dialog.folder': 'Choose a folder',
    'host.dialog.diagnostics': 'Save diagnostics',
    'host.dialog.zip_file': 'Zip archive',
    'host.media.episode': expect.stringContaining('{{episode}}') as string,
    'host.mpv.skip_intro': expect.stringContaining('{{key}}') as string,
    'host.mpv.skip_outro': expect.stringContaining('{{key}}') as string,
    'host.mpv.skip_recap': expect.stringContaining('{{key}}') as string,
    'host.mpv.chapter_intro': 'Intro',
    'host.mpv.chapter_outro': 'Outro',
    'host.mpv.chapter_recap': 'Recap',
    'host.tray.open': 'Open Moonreel',
    'host.tray.progress': expect.stringContaining('{{percent}}') as string,
    'host.tray.paused': 'Downloads paused',
    'host.tray.pause_all': 'Pause all',
    'host.tray.resume_all': 'Resume all',
    'host.tray.quit': 'Quit',
    'host.sleep.reason': 'Downloading episodes',
    'host.notify.done_title': 'Downloads finished',
    'host.notify.done_body': expect.stringContaining('{{done}}') as string,
    'host.notify.failed_body': expect.stringContaining('{{failed}}') as string,
    'host.notify.stopped_title': 'Downloads stopped',
    'host.notify.stopped_disk_full': 'The disk is full.',
    'host.notify.stopped_errors': 'Several downloads failed one after another.',
    'host.notify.stopped_other': 'Moonreel could not go on with the downloads.',
  };
  await waitFor(() => expect(sent).toHaveBeenCalledWith({ map }));
});

it('shows the window once, with the theme and motion of the settings in place', async () => {
  const shown: (string | undefined)[][] = [];
  installMocks({
    settings_get_all: () => ({ ...settingsFixture, 'ui.theme': 'light', 'ui.reduce_motion': 'on' }),
    app_show_window: () => {
      shown.push([document.documentElement.dataset.theme, document.documentElement.dataset.motion]);
      return null;
    },
  });
  openApp();

  await waitFor(() => expect(shown).toEqual([['light', 'reduced']]));
});

// The host keeps what it has to tell until then, and tells it once.
it.each([
  'moonreel://notify/toast',
  'moonreel://updates/available',
  'moonreel://updates/messages',
  'moonreel://engine/health-banner',
])('shows the window only once it hears %s', async (event) => {
  const shown = vi.fn(() => null);
  installMocks({ app_show_window: shown, settings_get_all: () => ({ ...settingsFixture, 'ui.reduce_motion': 'on' }) });
  type Invoke = (command: string, args: { event?: string }, options: unknown) => Promise<unknown>;
  const host = (window as unknown as { __TAURI_INTERNALS__: { invoke: Invoke } }).__TAURI_INTERNALS__;
  const answer = host.invoke;
  let listen = () => {};
  const held = new Promise<void>((resolve) => (listen = resolve));
  host.invoke = async (command, args, options) => {
    if (command === 'plugin:event|listen' && args.event === event) await held;
    return answer(command, args, options);
  };
  openApp();
  // All else that it waits for is there.
  await waitFor(() => expect(document.documentElement.dataset.motion).toBe('reduced'));
  expect(shown).not.toHaveBeenCalled();

  listen();

  await waitFor(() => expect(shown).toHaveBeenCalledTimes(1));
});

it('follows the system for the theme and for motion, also when the system changes', async () => {
  const matching = new Set<string>();
  const listeners = new Set<() => void>();
  vi.spyOn(window, 'matchMedia').mockImplementation(
    (media) =>
      ({
        get matches() {
          return matching.has(media);
        },
        addEventListener: (_: string, listener: () => void) => listeners.add(listener),
        removeEventListener: (_: string, listener: () => void) => listeners.delete(listener),
      }) as unknown as MediaQueryList,
  );
  installMocks({ settings_get_all: () => ({ ...settingsFixture, 'ui.theme': 'system' }) });
  openApp();
  const root = document.documentElement.dataset;
  await waitFor(() => expect([root.theme, root.motion]).toEqual(['dark', 'full']));

  matching.add('(prefers-color-scheme: light)');
  matching.add('(prefers-reduced-motion: reduce)');
  act(() => listeners.forEach((listener) => listener()));

  expect([root.theme, root.motion]).toEqual(['light', 'reduced']);
  vi.restoreAllMocks();
});

it('reaches the pages, the search field, the marks, Settings and the action of the screen with Tab, in that order', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/downloads/queue');
  await heading('Downloads');

  for (const name of ['Home', 'Browse', 'Watchlist', 'Downloads', 'History']) {
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('link', { name }));
  }
  await user.tab();
  expect(document.activeElement).toBe(search());
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('link', { name: 'Downloads, 3 in progress' }));
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('link', { name: 'Settings' }));
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('tab', { name: /^Queue/ }));
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('tabpanel'));
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Pause all' }));
});

it('searches from the field, and Back returns with the field as it was', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp();
  await heading('Search');

  await user.type(search(), 'sea & sky{Enter}');
  await waitFor(() => expect(router.state.location.search).toBe('?q=sea+%26+sky'));

  // The keys belong to the field until it is left.
  await user.keyboard('{Escape}');
  await user.keyboard('{Alt>}{ArrowLeft}{/Alt}');
  await waitFor(() => expect(router.state.location.search).toBe(''));
  expect((search() as HTMLInputElement).value).toBe('');

  await user.keyboard('{Alt>}{ArrowRight}{/Alt}');
  await waitFor(() => expect((search() as HTMLInputElement).value).toBe('sea & sky'));
});

it('leaves focus alone on the first screen', async () => {
  installMocks();
  openApp('/');

  const shown = await heading('Home');
  // The effects of the screen run after it is in the document.
  await act(() => Promise.resolve());

  expect(document.activeElement).not.toBe(shown);
});

it('focuses the heading of a new screen, and goes back with Escape and the mouse button', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp();
  await heading('Search');
  await act(() => router.navigate('/show/1'));
  const title = await heading('The Lantern Keeper');
  expect(document.activeElement).toBe(title);

  await user.keyboard('{Escape}');
  await waitFor(() => expect(router.state.location.pathname).toBe('/search'));

  await act(() => router.navigate('/history'));
  await act(() => fireEvent.mouseUp(window, { button: 3 }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/search'));
});

it('focuses the current page in the bar on Escape, and leaves a text field first', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp();
  await heading('Search');

  await user.click(search());
  // What was searched before lies over the field, and closes first.
  await screen.findByRole('listbox', { name: 'Recent searches' });
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('listbox')).toBeNull();
  await user.keyboard('{Escape}');
  expect(document.activeElement).toBe(document.body);

  await user.keyboard('{Escape}');
  // What is searched for is a part of browsing.
  expect(document.activeElement).toBe(screen.getByRole('link', { name: 'Browse' }));
});

it.each(['/', '{Control>}k{/Control}', '{Meta>}k{/Meta}'])('focuses the search field on %s', async (keys) => {
  installMocks();
  const user = userEvent.setup();
  openApp('/history');
  await heading('History');

  await user.keyboard(keys);

  expect(document.activeElement).toBe(search());
  expect((search() as HTMLInputElement).value).toBe('');
});

it('goes to Browse on Ctrl+2 and asks the host to quit on Ctrl+Q', async () => {
  const quit = vi.fn(() => null);
  installMocks({ app_quit: quit });
  const user = userEvent.setup();
  const router = openApp('/history');
  await heading('History');

  await user.keyboard('{Control>}2{/Control}');
  await heading('Browse');
  expect(router.state.location.pathname).toBe('/browse');

  await user.keyboard('{Control>}q{/Control}');
  await waitFor(() => expect(quit).toHaveBeenCalledOnce());
});

it('types a slash into the field that has focus', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp();
  await heading('Search');

  await user.type(search(), 'fate/zero');

  expect((search() as HTMLInputElement).value).toBe('fate/zero');
});

it('closes a dialog and a menu with Escape and stays on the screen', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/dev/gallery');
  await heading('Gallery');

  // The first button of the dialog section opens one, the one of the menu section a menu.
  for (const section of ['Dialog', 'Menu']) {
    const opener = screen.getByRole('heading', { name: section }).parentElement?.querySelector('button');
    if (!opener) throw new Error(`no opener below ${section}`);
    await user.click(opener);
    const layer = section === 'Dialog' ? 'dialog' : 'menu';
    await screen.findByRole(layer);

    await user.keyboard('{Escape}');

    await waitFor(() => expect(screen.queryByRole(layer)).toBeNull());
    expect(router.state.location.pathname).toBe('/dev/gallery');
    expect(document.activeElement).toBe(opener);
  }
});

it('holds the chosen theme and size in the gallery, and gives them back on leaving', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/dev/gallery');
  await heading('Gallery');
  const root = document.documentElement.dataset;
  await waitFor(() => expect(root.theme).toBe('dark'));

  await user.click(screen.getByRole('button', { name: 'light' }));
  await user.click(screen.getByRole('button', { name: 'controller' }));
  expect([root.theme, root.input]).toEqual(['light', 'controller']);
  await expectAccessible();

  await act(() => router.navigate('/search'));
  await waitFor(() => expect([root.theme, root.input]).toEqual(['dark', undefined]));
});

it('adds nothing to the history for a click in the bar at a page of that screen', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/');
  await heading('Home');
  const bar = screen.getByRole('navigation', { name: 'Main' });
  await user.click(within(bar).getByRole('link', { name: 'Settings' }));
  const page = await screen.findByRole('heading', { level: 2, name: 'General' });

  await user.click(within(bar).getByRole('link', { name: 'Settings' }));

  // The page is not built anew, and one step back leaves Settings.
  expect(screen.getByRole('heading', { level: 2, name: 'General' })).toBe(page);
  await act(() => router.navigate(-1));
  expect(router.state.location.pathname).toBe('/');
});
