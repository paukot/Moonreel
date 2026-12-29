// SPDX-License-Identifier: GPL-3.0-or-later
// What the show page keeps about a show, and what it says of one in each of its states.
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { commands } from '../../api/commands';
import type { LocalMediaFile } from '../../api/bindings/LocalMediaFile';
import { installMocks, type Answers } from '../../api/mocks';
import { episodesFixture } from '../../api/mocks/catalog';
import { scenario } from '../../api/mocks/scenarios';
import { useShowStore } from '../../features/show/store';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

const title = (name: string) => screen.findByRole('heading', { level: 1, name });
const rows = async () => within(await screen.findByRole('list', { name: 'Episodes' })).getAllByRole('listitem');
const row = async (at: number) => (await rows())[at];

const localFiles = (episodes: readonly string[]): LocalMediaFile[] =>
  episodes.map((episode, idx) => ({
    id: idx + 1,
    group_id: 1,
    anilist_id: 1,
    path: `/mnt/anime/Lantern/ep${episode}.mkv`,
    size_bytes: 500_000_000,
    mtime_unix: 1_735_000_000,
    episode,
    episode_sort: Number(episode),
    kind: 'episode',
    variant: null,
    sidecar_path: null,
    resolution: '1080p',
    audio_tags: null,
    video_codec: 'HEVC',
    release_group: null,
    missing: false,
    added_at: 1_735_000_000,
  }));

const LONG_EPISODES = Array.from({ length: 1100 }, (_, i) => String(i + 1));

const withEpisodes = (answers: Answers = {}, episodes: readonly string[] = episodesFixture) =>
  installMocks({ local_show_files: () => localFiles(episodes), ...answers });

it('marks an episode, and the row and the watchlist button follow', async () => {
  withEpisodes();
  const user = userEvent.setup();
  openApp('/show/1');
  await title('The Lantern Keeper');
  expect((await row(1)).textContent).not.toContain('Watched');
  expect(screen.getByRole('button', { name: 'Add to watchlist' })).toBeTruthy();

  await user.click(within(await row(1)).getByRole('button', { name: 'Options for episode 2' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Mark as watched' }));

  await waitFor(async () => expect((await row(1)).textContent).toContain('Watched'));
  expect(await screen.findByRole('button', { name: 'Watching' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Continue Ep 2.5' })).toBeTruthy();
});

it('marks all up to an episode in one call', async () => {
  const mark = vi.fn(() => null);
  withEpisodes({ progress_set: mark });
  const user = userEvent.setup();
  openApp('/show/1');

  await user.click(within(await row(3)).getByRole('button', { name: 'Options for episode 3' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Mark all up to here as watched' }));

  // The first is watched already.
  await waitFor(() => expect(mark).toHaveBeenCalledWith({ anilistId: 1, episodes: ['2', '2.5', '3'], watched: true }));
});

it('marks what was chosen in the select mode', async () => {
  const mark = vi.fn(() => null);
  withEpisodes({ progress_set: mark });
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();

  await user.click(screen.getByRole('button', { name: 'Select' }));
  const boxes = () => within(screen.getByRole('list', { name: 'Episodes' })).getAllByRole('checkbox');
  await user.click(boxes()[1]);
  await user.click(boxes()[3]);
  expect(screen.getByText('2 selected')).toBeTruthy();
  await expectAccessible();
  await user.click(screen.getByRole('button', { name: 'Mark watched' }));

  await waitFor(() => expect(mark).toHaveBeenCalledWith({ anilistId: 1, episodes: ['2', '3'], watched: true }));
  expect(screen.queryByRole('checkbox', { name: /Episode 2/ })).toBeNull();
});

it('asks about earlier episodes once a later one is marked, and takes no for an answer', async () => {
  withEpisodes();
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();

  await user.click(within(await row(3)).getByRole('button', { name: 'Options for episode 3' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Mark as watched' }));

  const offer = await screen.findByText('Mark episode 2 as watched too?');
  // Under the list, so that no row moves from under the pointer as it comes.
  const list = screen.getByRole('list', { name: 'Episodes' });
  expect(list.compareDocumentPosition(offer) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  const focus = vi.spyOn(HTMLElement.prototype, 'focus');
  await user.click(screen.getByRole('button', { name: 'Not now' }));
  expect(screen.queryByText('Mark episode 2 as watched too?')).toBeNull();
  // To the row the focus was last on, and without moving the page.
  expect(document.activeElement).toBe(rowButton(await row(3)));
  expect(focus).toHaveBeenLastCalledWith({ preventScroll: true });
  focus.mockRestore();
});

/** The row itself; its menu is the button beside it. */
const rowButton = (item: HTMLElement) => within(item).getAllByRole('button')[0];

/**
 * jsdom has no layout. The view is 600 high, the question is held at 500, and each row of
 * 44 stands where `top` puts it.
 */
function layout(top: (position: number) => number) {
  return vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    const box = (from: number, height: number) => ({ top: from, bottom: from + height }) as DOMRect;
    if (this.tagName === 'MAIN') return box(0, 600);
    if (this.textContent?.startsWith('Mark ') && this.getAttribute('role') === 'status') return box(500, 60);
    const item = this.closest('[role="listitem"]');
    return item ? box(top(Number(item.getAttribute('aria-posinset'))), 44) : box(0, 0);
  });
}

it('gives the focus to a row in view when the one it was on has been scrolled away', async () => {
  withEpisodes();
  await commands.progress_set(1, ['3'], true);
  const user = userEvent.setup();
  openApp('/show/1');
  await screen.findByText('Mark episode 2 as watched too?');
  const spy = layout((position) => (position === 1 ? -100 : 100 + position * 44));

  await act(async () => rowButton(await row(0)).focus());
  await user.click(screen.getByRole('button', { name: 'Not now' }));

  expect(document.activeElement).toBe(rowButton(await row(3)));
  spy.mockRestore();
});

it('does not count a row behind the bars as one in view', async () => {
  withEpisodes();
  await commands.progress_set(1, ['3'], true);
  const user = userEvent.setup();
  openApp('/show/1');
  await screen.findByText('Mark episode 2 as watched too?');
  screen.getByRole('main').style.scrollPaddingTop = '72px';
  const spy = layout((position) => (position === 1 ? 10 : 100 + position * 44));

  await act(async () => rowButton(await row(0)).focus());
  await user.click(screen.getByRole('button', { name: 'Not now' }));

  expect(document.activeElement).toBe(rowButton(await row(3)));
  spy.mockRestore();
});

it.each(['the focus reaches it', 'the question comes over it'])(
  'brings a focused row out from under the question, when %s',
  async (when) => {
    withEpisodes();
    if (when === 'the focus reaches it') await commands.progress_set(1, ['3'], true);
    openApp('/show/1');
    await rows();
    const main = screen.getByRole('main');
    const spy = layout((position) => (position === 4 ? 520 : position * 44));

    await act(async () => rowButton(await row(3)).focus());
    if (when !== 'the focus reaches it') await act(() => commands.progress_set(1, ['3'], true));

    // Its lower edge at 564, the ring around it, and the question at 500.
    await waitFor(() => expect(main.scrollTop).toBe(68));
    spy.mockRestore();
  },
);

it('names how many it asks about where the range has a hole', async () => {
  withEpisodes({}, LONG_EPISODES);
  await commands.progress_set(1, ['1', '2', '3', '9'], true);
  useShowStore.getState().decline('anilist-1', ['5']);
  openApp('/show/1');

  expect(await screen.findByText('Mark 4 earlier episodes as watched too?')).toBeTruthy();
});

it('takes the range from this visit’s own answer when a show is opened again', async () => {
  withEpisodes({}, LONG_EPISODES);
  await commands.progress_set(
    1,
    Array.from({ length: 98 }, (_, at) => String(at + 1)),
    true,
  );
  const router = openApp('/show/1');
  await screen.findByRole('button', { name: /Ep 99$/ });
  await act(() => router.navigate('/history'));
  await screen.findByRole('heading', { level: 1, name: 'History' });

  // Watched on while the page was away.
  await act(() => commands.progress_set(1, ['99', '100', '101'], true));
  await act(() => router.navigate(-1));

  await screen.findByRole('button', { name: /Ep 102$/ });
  expect(screen.getByRole('tab', { name: '101–200' }).getAttribute('aria-selected')).toBe('true');
});

it('does not ask again about what it was told to leave, nor offer back an episode marked unwatched', async () => {
  withEpisodes({}, LONG_EPISODES);
  await commands.progress_set(1, ['1', '2', '3'], true);
  await commands.progress_set(1, ['9'], true);
  const user = userEvent.setup();
  openApp('/show/1');
  await screen.findByText('Mark episodes 4–8 as watched too?');
  await user.click(screen.getByRole('button', { name: 'Not now' }));

  await act(() => commands.progress_set(1, ['4'], true));
  await waitFor(async () => expect((await row(3)).textContent).toContain('Watched'));
  expect(screen.queryByText(/as watched too/)).toBeNull();

  await user.click(within(await row(2)).getByRole('button', { name: 'Options for episode 3' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Mark as unwatched' }));
  await waitFor(async () => expect((await row(2)).textContent).not.toContain('Watched'));
  expect(screen.queryByText(/as watched too/)).toBeNull();
});

it('gives the focus to Select when a mark ends the select mode', async () => {
  withEpisodes();
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();

  await user.click(screen.getByRole('button', { name: 'Select' }));
  await user.click(within(await row(1)).getByRole('checkbox'));
  await user.click(screen.getByRole('button', { name: 'Mark watched' }));

  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Select' }));
});

it('keeps the range it began with while episodes are marked', async () => {
  withEpisodes({}, LONG_EPISODES);
  openApp('/show/1');
  await rows();

  await act(() => commands.progress_set(1, ['100'], true));

  expect(await screen.findByRole('button', { name: /Ep 101$/ })).toBeTruthy();
  expect(screen.getByRole('tab', { name: '1–100' }).getAttribute('aria-selected')).toBe('true');
});

it('puts a show on a list, and takes it off after asking', async () => {
  withEpisodes();
  const user = userEvent.setup();
  openApp('/show/1');
  await title('The Lantern Keeper');

  await user.click(screen.getByRole('button', { name: 'Add to watchlist' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Planning' }));
  await user.click(await screen.findByRole('button', { name: 'Planning' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Remove from watchlist' }));
  const dialog = await screen.findByRole('dialog', { name: 'Remove from watchlist?' });
  await expectAccessible(dialog);
  await user.click(within(dialog).getByRole('button', { name: 'Remove from watchlist' }));

  expect(await screen.findByRole('button', { name: 'Add to watchlist' })).toBeTruthy();
  // What was watched stays.
  expect((await row(0)).textContent).toContain('Watched');
});

it('forgets the marks too where that was ticked', async () => {
  const remove = vi.fn(() => null);
  installMocks({ library_remove: remove });
  const user = userEvent.setup();
  openApp('/show/1');
  await title('The Lantern Keeper');
  await user.click(screen.getByRole('button', { name: 'Add to watchlist' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Watching' }));

  await user.click(await screen.findByRole('button', { name: 'Watching' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Remove from watchlist' }));
  await user.click(screen.getByRole('checkbox', { name: 'Also forget watched episodes and resume positions' }));
  await user.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Remove from watchlist' }));

  await waitFor(() =>
    expect(remove).toHaveBeenCalledWith({ anilistId: 1, options: { forget_progress: true, also_on_trackers: false } }),
  );
});

it('changes the score from the watchlist button, which has the focus again', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/show/1');
  await title('The Lantern Keeper');
  await user.click(screen.getByRole('button', { name: 'Add to watchlist' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Watching' }));

  await user.click(await screen.findByRole('button', { name: 'Watching' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Score and dates…' }));
  const dialog = await screen.findByRole('dialog', { name: 'Score and dates' });
  within(dialog).getByRole('slider', { name: 'Score' }).focus();
  await user.keyboard('{End}');
  await user.click(within(dialog).getByRole('button', { name: 'Save' }));

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Watching' })));
  // Opened anew, it shows what was saved.
  await user.click(screen.getByRole('button', { name: 'Watching' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Score and dates…' }));
  expect((await screen.findByRole('dialog')).textContent).toContain('10 out of 10');
});

it('opens "Wrong show?" after the score dialog without their taking one place', async () => {
  const said = vi.spyOn(console, 'error');
  installMocks();
  const user = userEvent.setup();
  openApp('/show/4');
  await title('Harbour Lights');
  await user.click(screen.getByRole('button', { name: 'Add to watchlist' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Watching' }));
  await user.click(await screen.findByRole('button', { name: 'Watching' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Score and dates…' }));
  const dialog = await screen.findByRole('dialog', { name: 'Score and dates' });
  await user.click(within(dialog).getByRole('button', { name: 'Cancel' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

  await user.click(screen.getByRole('button', { name: /Check match/ }));
  await screen.findByRole('dialog');

  expect(said).not.toHaveBeenCalled();
  said.mockRestore();
});

it('identifies a show without an ID before it keeps anything, and takes its new address', async () => {
  let answer: (id: number) => void = () => {};
  const identify = vi.fn(() => new Promise<number>((resolve) => (answer = resolve)));
  installMocks({ catalog_identify: identify });
  const user = userEvent.setup();
  const router = openApp('/search?q=paper');
  await screen.findByRole('list', { name: 'Results' });
  await router.navigate('/show/local/7');
  await title('Paper Harbour');
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Add to watchlist' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Planning' }));
  expect(await screen.findByRole('button', { name: 'Identifying…' })).toBeTruthy();
  answer(5);

  expect(await screen.findByRole('button', { name: 'Planning' })).toBeTruthy();
  expect(router.state.location.pathname).toBe('/show/5');
  expect(identify).toHaveBeenCalledWith({ localId: 7 });
  // The page without the ID is not in the history.
  await router.navigate(-1);
  expect(router.state.location.pathname).toBe('/search');
});

it('says why a show could not be identified, and keeps nothing', async () => {
  const { answers } = scenario(['identify-fails']);
  const set = vi.fn(() => null);
  installMocks({ ...answers, library_set_entry: set });
  const user = userEvent.setup();
  openApp('/show/local/7');
  await title('Paper Harbour');

  await user.click(screen.getByRole('button', { name: 'Add to watchlist' }));
  await user.click(await screen.findByRole('menuitemradio', { name: 'Planning' }));

  // A toast is drawn, and said by a live region too.
  expect((await screen.findAllByText('Show not identified')).length).toBeGreaterThan(0);
  expect(screen.getByRole('button', { name: 'Add to watchlist' })).toBeTruthy();
  expect(set).not.toHaveBeenCalled();
});

it('says when a show that has not aired starts, in the place of the list', async () => {
  installMocks();
  openApp('/show/3');
  await title('The Lantern Keeper: The Long Night');

  expect(await screen.findByText(/^Starts on .*5/)).toBeTruthy();
  expect(screen.queryByRole('list', { name: 'Episodes' })).toBeNull();
  expect(screen.queryByRole('alert')).toBeNull();
  expect(screen.getByRole('button', { name: 'Play' }).hasAttribute('disabled')).toBe(true);
  const header = document.querySelector<HTMLElement>('main header')!;
  expect(within(header).getByText('Not yet aired').closest('ul')!.textContent).toBe(
    'OVA2027Not yet aired1 episode24 min',
  );
  await expectAccessible();
});

it('says when it starts also where the source does not list it yet', async () => {
  installMocks({ engine_episodes: () => Promise.reject({ code: 'engine.result_shifted', retryable: false }) });
  openApp('/show/3');

  expect(await screen.findByText(/^Starts on .*5/)).toBeTruthy();
  expect(screen.queryByText('Not available from the current source.')).toBeNull();
});

it('says what is known of a show, and leads to those beside it', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/show/1');
  await title('The Lantern Keeper');

  const header = document.querySelector<HTMLElement>('main header')!;
  expect(within(header).getByText('Finished').closest('ul')!.textContent).toBe('TV2026Finished4 episodes24 min★ 8.1');
  expect(within(header).getByText('灯台守').getAttribute('lang')).toBe('ja');
  expect(screen.getByText(/^A keeper stays with the light/)).toBeTruthy();
  await user.click(screen.getByRole('link', { name: /Second Watch/ }));

  await title('The Lantern Keeper: Second Watch');
  expect(router.state.location.pathname).toBe('/show/2');
  expect(screen.getByText(/^Episode 5 airs in/)).toBeTruthy();
});

it('opens the show on AniList through the host, where it has an ID', async () => {
  const open = vi.fn(() => null);
  installMocks({ app_open_external: open });
  const user = userEvent.setup();
  openApp('/show/1');
  await title('The Lantern Keeper');

  await user.click(screen.getByRole('button', { name: 'More' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Open on AniList' }));

  expect(open).toHaveBeenCalledWith({ url: 'https://anilist.co/anime/1' });
});

it('has nothing to open for a show without an ID', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/show/local/7');
  await title('Paper Harbour');

  await user.click(screen.getByRole('button', { name: 'More' }));

  expect(await screen.findByRole('menuitem', { name: 'Copy title' })).toBeTruthy();
  expect(screen.queryByRole('menuitem', { name: 'Open on AniList' })).toBeNull();
});

it('says how old what is shown is, while AniList cannot be reached', async () => {
  const { answers } = scenario(['stale']);
  installMocks(answers);
  openApp('/show/1');
  await title('The Lantern Keeper');

  expect(await screen.findByText('Last updated 3 days ago')).toBeTruthy();
  await expectAccessible();
});

it('marks a show whose entry was guessed', async () => {
  installMocks();
  openApp('/show/4');
  await title('Harbour Lights');

  expect(screen.getByText('Check match')).toBeTruthy();
});

it('cuts a long list into ranges, and jumps to an episode in another', async () => {
  withEpisodes({}, LONG_EPISODES);
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();
  const tab = (name: string) => screen.getByRole('tab', { name });
  expect(screen.getAllByRole('tab')).toHaveLength(11);
  expect(tab('1–100').getAttribute('aria-selected')).toBe('true');

  await user.click(tab('101–200'));
  await waitFor(async () => expect((await row(0)).textContent).toContain('101'));

  await user.type(screen.getByRole('textbox', { name: 'Jump to episode' }), '1050{Enter}');

  await waitFor(() => expect(tab('1001–1100').getAttribute('aria-selected')).toBe('true'));
  await waitFor(() => expect(document.activeElement?.textContent).toContain('Episode 1050'));
});

it('says that the list has no such episode', async () => {
  withEpisodes({}, LONG_EPISODES);
  const user = userEvent.setup();
  openApp('/show/1');
  await rows();

  await user.type(screen.getByRole('textbox', { name: 'Jump to episode' }), '2000{Enter}');

  expect(screen.getByText('There is no episode 2000 in this list.')).toBeTruthy();
});
