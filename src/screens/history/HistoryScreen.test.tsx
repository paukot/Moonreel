// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { HistoryItem } from '../../api/bindings/HistoryItem';
import type { HistoryPage } from '../../api/bindings/HistoryPage';
import type { HistoryRange } from '../../api/bindings/HistoryRange';
import { commands } from '../../api/commands';
import { installMocks, type Answers } from '../../api/mocks';
import { homeShowFixture } from '../../api/mocks/catalog';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

/** Noon, so that a few hours either way stay within the day. */
const NOW = new Date(2026, 8, 30, 12, 0);

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(NOW);
});

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

function open(name?: ScenarioName, more: Answers = {}) {
  const { answers, pictures } = scenario(name ? [name] : []);
  installMocks({ ...answers, ...more }, {}, pictures);
  return openApp('/history');
}

const list = () => screen.findByRole('list', { name: 'History' });
const items = async () => within(await list()).getAllByRole('listitem');
/** The row of a sitting, which is the first button of its item. */
const row = async (at: number) => within((await items())[at]).getAllByRole('button')[0];
const headings = () => screen.queryAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);

const sitting = (id: number, at: Date, anilist = 31): HistoryItem => ({
  id,
  show: homeShowFixture(anilist),
  episode: String(id),
  started_at: at.getTime() / 1000,
  seconds_watched: 1440,
  backend: 'embedded',
  mode: 'dub',
  file_id: 500 + id,
  position: 0,
  duration: 1440,
  watched: true,
});

const only = (...rows: HistoryItem[]): Answers => ({
  history_list: (): HistoryPage => ({ items: rows, next: null }),
});

it('lists the sittings under their days, the newest first', async () => {
  open(
    undefined,
    only(
      sitting(3, new Date(2026, 8, 30, 9, 40)),
      sitting(2, new Date(2026, 8, 29, 23, 59)),
      sitting(1, new Date(2025, 11, 31, 8, 0)),
    ),
  );

  await list();
  expect(headings()).toEqual(['Today', 'Yesterday', 'Wednesday, December 31, 2025']);
  expect((await row(0)).textContent).toBe('Lamp and LedgerEpisode 3 Watched9:40 AM 24 minWatch again');
  await expectAccessible();
});

it('leaves the year out of a day of this one', async () => {
  open(undefined, only(sitting(1, new Date(2026, 2, 28, 20, 0))));

  await list();
  expect(headings()).toEqual(['Saturday, March 28']);
});

it('calls it yesterday once midnight has passed', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  vi.setSystemTime(new Date(2026, 8, 30, 23, 59, 50));
  open(undefined, only(sitting(1, new Date(2026, 8, 30, 21, 0))));
  await list();
  expect(headings()).toEqual(['Today']);

  await act(() => vi.advanceTimersByTimeAsync(11_000));

  expect(headings()).toEqual(['Yesterday']);
});

it('calls it yesterday within a minute of waking past midnight', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  vi.setSystemTime(new Date(2026, 8, 30, 22, 0));
  open(undefined, only(sitting(1, new Date(2026, 8, 30, 21, 0))));
  await list();

  // A computer that sleeps: its clock goes on, and the timers of the page stand still.
  vi.setSystemTime(new Date(2026, 9, 1, 8, 0));
  await act(() => vi.advanceTimersByTimeAsync(60_000));

  expect(headings()).toEqual(['Yesterday']);
});

it('shows the title of a row as a tooltip on focus, since the row may cut it', async () => {
  open(undefined, only(sitting(1, new Date(2026, 8, 30, 9, 0))));
  const user = userEvent.setup();
  await list();
  act(() => screen.getByRole('button', { name: 'Clear…' }).focus());
  expect(screen.getAllByText('Lamp and Ledger')).toHaveLength(1);

  await user.tab();

  expect(screen.getAllByText('Lamp and Ledger')).toHaveLength(2);
});

it('reads further as the end of the list comes near, and each sitting once', async () => {
  const ranges: HistoryRange[] = [];
  const history = (await import('../../api/mocks/library')).libraryMock(() => {
    throw new Error('Not asked for.');
  });
  open(undefined, {
    history_list: (args) => {
      ranges.push(args.range as HistoryRange);
      return history.history_list(args);
    },
  });

  await list();
  const main = screen.getByRole('main');
  expect((await items())[0].getAttribute('aria-setsize')).toBe('100');
  expect(ranges).toHaveLength(1);

  // The end of the first page comes into view, as far down as a scrollbar would go.
  fireEvent.scroll(main, { target: { scrollTop: parseFloat((await list()).style.height) - 700 } });

  await waitFor(async () => expect((await items()).at(-1)?.getAttribute('aria-setsize')).toBe('200'));
  expect(ranges).toHaveLength(2);
  expect(ranges[1].before).toBeTruthy();
});

it('says why a further page could not be read, and asks again only on request', async () => {
  const read = unreadable();
  let asked = 0;
  open(undefined, {
    history_list: ({ range }) => {
      if (!(range as HistoryRange).before) {
        return { items: [sitting(2, new Date(2026, 8, 30, 9, 0))], next: { started_at: 1, id: 2 } };
      }
      asked += 1;
      return read.answer();
    },
  });
  const user = userEvent.setup();

  await screen.findByRole('alert');
  expect(asked).toBe(1);
  await pressAndFail(user, read);
  expect(asked).toBe(2);

  read.recover(() => ({ items: [sitting(1, new Date(2026, 8, 29, 9, 0))], next: null }));
  await user.click(screen.getByRole('button', { name: 'Retry' }));

  await waitFor(async () => expect(await items()).toHaveLength(2));
  expect(screen.queryByRole('alert')).toBeNull();
  // The button has gone: the focus goes on where the reading did.
  const next = await row(1);
  await waitFor(() => expect(document.activeElement).toBe(next));
});

it('keeps Retry while the history is asked for again', async () => {
  const read = unreadable();
  open(undefined, { history_list: read.answer });
  const user = userEvent.setup();

  await screen.findByRole('alert');
  await pressAndFail(user, read);
});

it('plays a sitting again from where it was left, in its version', async () => {
  const play = vi.fn(() => 1);
  open(undefined, { ...only(sitting(7, new Date(2026, 8, 30, 9, 0))), player_play: play });
  const user = userEvent.setup();

  await user.click(await row(0));

  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  expect(play.mock.calls[0]).toEqual([
    { request: expect.objectContaining({ show: { anilist: 31 }, episode: '7', mode: 'dub', start: 'resume' }) },
  ]);
});

it('goes on with what was left midway, and says how much is left', async () => {
  open(undefined, only({ ...sitting(7, new Date(2026, 8, 30, 9, 0)), position: 480, watched: false }));

  const one = await row(0);

  expect(one.textContent).toContain('16 min left');
  expect(one.textContent).toContain('Resume');
  expect(within(one).getByRole('progressbar', { name: 'Watch progress' })).toBeTruthy();
  await expectAccessible();
});

it('opens the show where the file is gone, and says so', async () => {
  const play = vi.fn(() => 1);
  const router = open(undefined, {
    ...only({ ...sitting(7, new Date(2026, 8, 30, 9, 0)), file_id: null }),
    player_play: play,
  });
  const user = userEvent.setup();
  expect((await row(0)).textContent).toContain('Not on this computer');

  await user.click(await row(0));

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/31'));
  expect(play).not.toHaveBeenCalled();
});

it('opens the show of a row, and takes a row out with the focus on its neighbour', async () => {
  const router = open();
  const user = userEvent.setup();
  const second = (await row(1)).textContent;
  (await row(0)).focus();

  await user.keyboard('{Shift>}{F10}{/Shift}');
  await user.click(await screen.findByRole('menuitem', { name: 'Remove from history' }));

  await waitFor(async () => expect((await row(0)).textContent).toBe(second));
  await waitFor(async () => expect(document.activeElement).toBe(await row(0)));

  await user.keyboard('{Shift>}{F10}{/Shift}');
  await user.click(await screen.findByRole('menuitem', { name: 'Open show' }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/1'));
});

it('offers what to clear with what each keeps, the mildest chosen', async () => {
  const cleared = vi.spyOn(commands, 'history_clear');
  open();
  const user = userEvent.setup();
  await list();

  await user.click(screen.getByRole('button', { name: 'Clear…' }));
  const dialog = await screen.findByRole('dialog', { name: 'Clear history' });
  expect(within(dialog).getAllByRole('radio')).toHaveLength(4);
  expect(
    within(dialog)
      .getByRole('radio', { name: /^History list only/ })
      .getAttribute('aria-checked'),
  ).toBe('true');
  await expectAccessible(dialog);

  await user.click(within(dialog).getByRole('radio', { name: /^Recent searches/ }));
  await user.click(within(dialog).getByRole('button', { name: 'Clear' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(cleared).toHaveBeenLastCalledWith('searches');
  expect((await items()).length).toBeGreaterThan(0);

  await user.click(screen.getByRole('button', { name: 'Clear…' }));
  await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Clear' }));
  expect(await screen.findByText('Episodes you watch appear here.')).toBeTruthy();
  expect(cleared).toHaveBeenLastCalledWith('events');
});

it('keeps the dialog open when nothing could be cleared, and says why', async () => {
  open(undefined, { history_clear: () => Promise.reject({ code: 'storage.io', retryable: true }) });
  const user = userEvent.setup();
  await list();

  await user.click(screen.getByRole('button', { name: 'Clear…' }));
  await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Clear' }));

  expect(await screen.findAllByText(/could not/i)).not.toEqual([]);
  expect(screen.getByRole('dialog', { name: 'Clear history' })).toBeTruthy();
});

it('says of an empty history what appears there, and still offers to clear', async () => {
  open('empty');

  await screen.findByText('Episodes you watch appear here.');
  expect(screen.getByRole('button', { name: 'Clear…' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Search' })).toBeTruthy();
  await expectAccessible();
});

it('offers to read the history again that could not be read', async () => {
  open('lists-fail');

  const alert = await screen.findByRole('alert');

  expect(within(alert).getByRole('button', { name: 'Retry' })).toBeTruthy();
  await expectAccessible();
});

it('takes in a sitting that was added elsewhere', async () => {
  let rows = [sitting(1, new Date(2026, 8, 30, 9, 0))];
  open(undefined, { history_list: (): HistoryPage => ({ items: rows, next: null }) });
  await list();

  rows = [sitting(2, new Date(2026, 8, 30, 11, 0)), ...rows];
  await act(() => emit('moonreel://library/changed', { anilist_id: 31 }));

  await waitFor(async () => expect(await items()).toHaveLength(2));
});
