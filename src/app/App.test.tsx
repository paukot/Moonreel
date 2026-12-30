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
import { inSentences } from '../components/changeText';
import { playingFixture } from '../api/mocks/player';
import {
  catalogFixture,
  continueFixture,
  episodesFixture,
  FOLDERS,
  homeShowFixture,
  listingsFixture,
} from '../api/mocks/catalog';
import { castFixture, characterFixture, filtersFixture, foundFixture, staffFixture } from '../api/mocks/rows';
import { settingsFixture } from '../api/mocks/settings';
import { statsFixture } from '../api/mocks/stats';
import { systemCopiesFixture } from '../api/mocks/setup';
import { opening } from '../features/home/opening';
import { TOOL_NAMES } from '../features/setup/tools';
import { backendsFixture } from '../api/mocks/player';
import languages from '../locales/languages.json';
import { openApp } from '../test/app';
import { expectAccessible } from '../test/axe';

afterEach(async () => {
  // What is still drawn is drawn anew in English, for which its pictures need the host.
  await i18next.changeLanguage('en');
  clearMocks();
  delete document.documentElement.dataset.theme;
  delete document.documentElement.dataset.motion;
});

const bootstrap = (more: object = {}) => ({
  version: '1.0.0',
  install_kind: 'appimage',
  repository: 'https://github.com/paukot/Moonreel',
  settings: settingsFixture,
  setup: { completed: true, notice_accepted: true },
  ...more,
});
const heading = (name: string) => screen.findByRole('heading', { level: 1, name });
const search = () => screen.findByRole('searchbox', { name: 'Search' });

const SCREENS = [
  ['/', 'Home'],
  ['/library', 'My Library'],
  ['/browse', 'Browse'],
  ['/schedule', 'Schedule'],
  // The names of before, which lead to Browse.
  ['/discover', 'Browse'],
  ['/search?q=lantern', 'Browse'],
  ['/show/1', 'The Lantern Keeper'],
  ['/show/1?tab=more', 'The Lantern Keeper'],
  ['/show/1?tab=details', 'The Lantern Keeper'],
  ['/show/1?tab=cast', 'The Lantern Keeper'],
  ['/show/1?tab=related', 'The Lantern Keeper'],
  ['/show/1?tab=reviews', 'The Lantern Keeper'],
  ['/studio/44', 'Studio Breakwater'],
  ['/staff/12', 'Hana Mori'],
  ['/staff/12?part=work', 'Hana Mori'],
  ['/character/11', 'The Keeper'],
  ['/watchlist', 'My List'],
  ['/history', 'History'],
  ['/notifications', 'Notifications'],
  ['/stats', 'Statistics'],
  ['/profile', 'Profile'],
  ['/settings/general', 'Settings'],
  ['/settings/playback', 'Settings'],
  ['/settings/players', 'Settings'],
  ['/settings/library', 'Settings'],
  ['/settings/advanced', 'Settings'],
  ['/settings/privacy', 'Settings'],
  ['/settings/updates', 'Settings'],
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

it.each(['/setup', '/watch'])('has no navigation or search at %s', async (path) => {
  const completed = path !== '/setup';
  installMocks({
    app_bootstrap: () => bootstrap({ setup: { completed, notice_accepted: completed } }),
  });
  openApp(path);

  await screen.findByRole('heading', { level: 1 });
  expect(screen.queryByRole('navigation')).toBeNull();
  expect(screen.queryByRole('button', { name: 'Search anime…' })).toBeNull();
  fireEvent.keyDown(document.body, { key: 'k', ctrlKey: true });
  expect(screen.queryByRole('dialog', { name: 'Search' })).toBeNull();
});

const messages = import.meta.glob<{ default: object }>(['../locales/en/*.json', '!../locales/en/_notes.json'], {
  eager: true,
});

// What the source says is shown as it is. The "x" is Base UI's, in a progress bar.
const DATA = new Set([
  ...Object.values(FOLDERS),
  ...episodesFixture,
  ...recentSearchesFixture,
  // The collections of the user.
  'Rainy days',
  'With the family',
  ...((info) => [
    ...info.episode_titles.map(({ title }) => title),
    ...[...info.studios, ...info.producers, ...info.tags, ...info.staff, ...info.characters].map(({ name }) => name),
    ...info.characters.map((one) => one.va_name ?? ''),
    // Their initials stand where there is no portrait.
    ...info.staff.map(({ name }) => name.slice(0, 1)),
    ...info.characters.flatMap(({ name, va_name }) => [name.slice(0, 1), va_name?.slice(0, 1) ?? '']),
    ...info.staff.map(({ role }) => role!),
    ...info.recommendations.map((show) => show.title_english!),
    ...info.external_links.flatMap(({ site, language }) => [site, language ?? '']),
    ...info.reviews.map(({ summary }) => summary),
    info.hashtag!,
  ])(catalogFixture({ anilist: 1 }).info!),
  ...(({ title_native, synopsis, genres, relations }) => [
    title_native!,
    synopsis!,
    opening(synopsis!),
    ...genres,
    ...relations.map((related) => related.title_english!),
  ])(catalogFixture({ anilist: 1 }).info!),
  'x',
  // Paths and addresses, and a player's name as the user wrote it.
  ...backendsFixture.flatMap((one) => (one.path ? [one.path] : [])),
  settingsFixture['players.custom_name'],
  ...languages.map((language) => language.name),
  'TAB',
  'Shift+n',
  'ESC',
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
  'www.dailymotion.com',
  'www.youtube.com',
  'github.com',
  'raw.githubusercontent.com',
  'codeload.github.com',
  'objects.githubusercontent.com',
  'release-assets.githubusercontent.com',
  ...continueFixture().map((card) => card.show.title),
  ...statsFixture().watched.studios.map(({ name }) => name),
  // The changelog is English, and its days are written by `Intl`.
  ...changelog.flatMap((entry) => [
    ...entry.intro,
    entry.version ?? '',
    ...entry.sections.flatMap((section) => section.points.flatMap((point) => inSentences(point))),
    new Intl.DateTimeFormat('en-XA', { dateStyle: 'long', timeZone: 'UTC' }).format(
      new Date(`${entry.date}T00:00:00Z`),
    ),
  ]),
  // AniList's own names of its genres, tags and people.
  ...filtersFixture.genres,
  ...filtersFixture.tags.flatMap(({ name, category }) => [name, category!.replace('-', ': ')]),
  ...foundFixture('').people.map(({ name }) => name),
  ...[staffFixture(12).staff.person, characterFixture(11).character.character].flatMap((one) => [
    one.name,
    one.native_name!,
    one.description!,
  ]),
  ...staffFixture(12).staff.occupations,
  ...staffFixture(12).staff.worked.map(({ role }) => role!),
  ...castFixture.flatMap(({ character, voices }) => [
    character.name,
    ...voices.flatMap(({ person, language }) => [person.name, language!]),
  ]),
  // What the mock's lists and history are of.
  ...[31, 32, 33, 34].map((id) => homeShowFixture(id).title),
  // The programs: their own names, where they are and the command that installs them.
  ...Object.values(TOOL_NAMES),
  ...Object.values(systemCopiesFixture).map((copy) => copy.path),
  'sudo pacman -S --needed mpv ffmpeg',
  // Local library root fixture path and label.
  'Downloads',
  '/run/media/user/data/Downloads',
  ...Object.values(listingsFixture()).flatMap((list) => list.map((show) => show.title_english!)),
  // Days of the week are written by `Intl`.
  ...Array.from({ length: 7 }, (_, day) =>
    new Intl.DateTimeFormat('en-XA', { weekday: 'short' }).format(new Date(2024, 0, day + 1)),
  ),
]);

/** Numbers, sizes, times of a video or of a day, and the day itself, are written by `Intl`. */
const BY_INTL =
  /^(\d+|\d+ hr(, \d+ min)?|[A-Z][a-z]{2}|\d{1,3}(,\d{3})+|[A-Z][a-z]{2} \d{1,2}, \d{4}|\d{1,3}%|\d+(\.\d)? [kMG]B(\/s)?|\d+(\.\d)? seconds|\d{1,2}:\d\d(\s[AP]M)?|in \d+ (day|hour|minute)s?|\d+ (day|hour|minute)s? ago|[A-Z][a-z]+ \d{1,2}(, \d{4})?\s–\s([A-Z][a-z]+ )?\d{1,2}, \d{4}|(Mon|Tues|Wednes|Thurs|Fri|Satur|Sun)day, [A-Z][a-z]+ \d{1,2}(, \d{4})?)$/;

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
  await act(() => emit('moonreel://player/state', playingFixture));
  // The bar is the last region: the toasts have one of their own.
  const more = await screen.findAllByRole('button', { name: /^\[Móré/ });
  await user.click(more[more.length - 1]);
  await screen.findByRole('dialog');

  expect(untranslated()).toEqual([]);
});

it('draws every text of the search and of the filters from the locale files', async () => {
  installPseudo({ history_recent_searches: () => [] });
  const user = userEvent.setup();
  openApp('/browse?genre=Drama&source=ORIGINAL&score=60-90&minutes=-30&list=no');
  await user.click(await screen.findByRole('button', { name: /Móré fíltérš/ }));
  await screen.findByRole('dialog');
  expect(untranslated()).toEqual([]);
  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

  fireEvent.keyDown(document.body, { key: 'k', ctrlKey: true });
  const palette = await screen.findByRole('dialog');
  expect(untranslated()).toEqual([]);
  await user.type(within(palette).getByRole('searchbox'), 'mori');
  await within(palette).findByText('Hana Mori');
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
  let record = { completed: false, notice_accepted: false };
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

  await step('Your anime folders');
  expect(untranslated()).toEqual([]);
  await press('Continue');

  await step('Connect an account');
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
  if (path !== '/watch') await screen.findByRole('alert');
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
  await heading('Schedule');

  await act(() => emit('moonreel://notify/toast', { code: 'app.internal', level: 'warning' }));

  expect(await screen.findAllByText('Something went wrong inside Moonreel.')).not.toEqual([]);
});

it('has words for a toast that is not an error', async () => {
  installMocks();
  openApp();
  await heading('Schedule');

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
    'host.dialog.subtitles_file': 'Subtitles',
    'host.dialog.all_files': 'All files',
    'host.dialog.program': 'Choose the player program',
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
    'host.sign_in.title': 'You can close this page',
    'host.sign_in.body': 'Moonreel has the answer and goes on by itself.',
    'host.notify.airing_body': expect.stringContaining('{{episode}}') as string,
    'host.notify.new_local_one': '1 new anime episode detected in your library',
    'host.notify.new_local_other': expect.stringContaining('{{count}}') as string,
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
it.each(['moonreel://notify/toast'])('shows the window only once it hears %s', async (event) => {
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

it('reaches the pages, the search, and the menu with Settings with Tab, in that order', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/history');
  await heading('History');

  for (const name of ['Home', 'My Library', 'Browse', 'Schedule', 'My List', 'History']) {
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('link', { name }));
  }
  // jsdom has no container queries, so what stands for the pages in a narrow window is drawn too.
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Menu' }));
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Search anime…' }));
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: /^Notifications/ }));
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Accounts and settings' }));
});

it('searches from the bar, and Back returns to where that was', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp();
  await heading('Schedule');

  await user.click(screen.getByRole('button', { name: 'Search anime…' }));
  await user.type(await search(), 'sea & sky{Enter}');
  await waitFor(() => expect(router.state.location.search).toBe('?q=sea+%26+sky'));
  const field = await screen.findByRole<HTMLInputElement>('searchbox', { name: 'Search the catalog' });
  expect(field.value).toBe('sea & sky');

  await user.keyboard('{Alt>}{ArrowLeft}{/Alt}');
  await waitFor(() => expect(router.state.location.pathname).toBe('/schedule'));
  await user.keyboard('{Alt>}{ArrowRight}{/Alt}');
  const again = await screen.findByRole<HTMLInputElement>('searchbox', { name: 'Search the catalog' });
  expect(again.value).toBe('sea & sky');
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
  await heading('Schedule');
  await act(() => router.navigate('/show/1'));
  const title = await heading('The Lantern Keeper');
  expect(document.activeElement).toBe(title);

  await user.keyboard('{Escape}');
  await waitFor(() => expect(router.state.location.pathname).toBe('/schedule'));

  await act(() => router.navigate('/history'));
  await act(() => fireEvent.mouseUp(window, { button: 3 }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/schedule'));
});

it('focuses the current page in the bar on Escape, and leaves a text field first', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/browse');
  await heading('Browse');

  await user.click(screen.getByRole('searchbox', { name: 'Search the catalog' }));
  await user.keyboard('{Escape}');
  expect(document.activeElement).toBe(document.body);

  await user.keyboard('{Escape}');
  expect(document.activeElement).toBe(screen.getByRole('link', { name: 'Browse' }));
});

it.each(['/', '{Control>}k{/Control}', '{Meta>}k{/Meta}'])('opens the search on %s', async (keys) => {
  installMocks();
  const user = userEvent.setup();
  openApp('/history');
  await heading('History');

  await user.keyboard(keys);

  const field = await search();
  await waitFor(() => expect(document.activeElement).toBe(field));
  expect((field as HTMLInputElement).value).toBe('');
});

it('goes to My Library on Ctrl+2 and asks the host to quit on Ctrl+Q', async () => {
  const quit = vi.fn(() => null);
  installMocks({ app_quit: quit });
  const user = userEvent.setup();
  const router = openApp('/history');
  await heading('History');

  await user.keyboard('{Control>}2{/Control}');
  await heading('My Library');
  expect(router.state.location.pathname).toBe('/library');

  await user.keyboard('{Control>}q{/Control}');
  await waitFor(() => expect(quit).toHaveBeenCalledOnce());
});

it('types a slash into the field that has focus', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/browse');
  await heading('Browse');
  const field = screen.getByRole<HTMLInputElement>('searchbox', { name: 'Search the catalog' });

  await user.type(field, 'fate/zero');

  expect(field.value).toBe('fate/zero');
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

  await act(() => router.navigate('/schedule'));
  await waitFor(() => expect([root.theme, root.input]).toEqual(['dark', undefined]));
});

it('adds nothing to the history for a click in the bar at a page of that screen', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/');
  await heading('Home');
  const settings = async () => {
    await user.click(screen.getByRole('button', { name: 'Accounts and settings' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Settings' }));
  };
  await settings();
  const page = await screen.findByRole('heading', { level: 2, name: 'Library' });

  await settings();

  // The page is not built anew, and one step back leaves Settings.
  expect(screen.getByRole('heading', { level: 2, name: 'Library' })).toBe(page);
  await act(() => router.navigate(-1));
  expect(router.state.location.pathname).toBe('/');
});
