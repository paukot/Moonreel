// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { downloadFixture, downloadsMock } from '../../api/mocks/downloads';
import { moved } from '../../features/downloads/reorder';
import { openApp } from '../../test/app';
import { dropAt, placeFor } from './drop';

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

async function open() {
  const host = downloadsMock([1, 2, 3].map((id) => downloadFixture(id)));
  const reorder = vi.fn(host.downloads_reorder);
  installMocks({ ...host, downloads_reorder: reorder });
  openApp('/downloads/queue');
  await screen.findByRole('list', { name: 'Download queue' });
  return reorder;
}

const handle = (episode: number) => screen.getByRole('button', { name: `Move The Lantern Keeper, episode ${episode}` });
const episodes = () =>
  within(screen.getByRole('list', { name: 'Download queue' }))
    .getAllByRole('listitem')
    .map((row) => /Episode (\d)/.exec(row.textContent ?? '')?.[1]);
const sent = (reorder: Awaited<ReturnType<typeof open>>) => reorder.mock.calls.map(([args]) => args.ids);

it('moves a job down and up by the keys, and keeps the focus on it', async () => {
  const reorder = await open();
  const user = userEvent.setup();
  handle(1).focus();

  await user.keyboard('{Alt>}{ArrowDown}{/Alt}');
  await waitFor(() => expect(episodes()).toEqual(['2', '1', '3']));
  await waitFor(() => expect(document.activeElement).toBe(handle(1)));
  expect(screen.getByText('Moved to position 2 of 3')).toBeDefined();

  await user.keyboard('{Alt>}{ArrowUp}{/Alt}');
  await waitFor(() => expect(episodes()).toEqual(['1', '2', '3']));
  await waitFor(() => expect(document.activeElement).toBe(handle(1)));
  expect(sent(reorder)).toEqual([
    [2, 1, 3],
    [1, 2, 3],
  ]);
});

it('sends nothing for a move past an end', async () => {
  const reorder = await open();
  handle(1).focus();

  await userEvent.keyboard('{Alt>}{ArrowUp}{/Alt}');

  expect(sent(reorder)).toEqual([]);
});

it('moves a job from its menu, without dragging', async () => {
  const reorder = await open();
  const user = userEvent.setup();

  await user.click(screen.getByRole('button', { name: 'More actions for The Lantern Keeper, episode 3' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Move up' }));

  await waitFor(() => expect(sent(reorder)).toEqual([[1, 3, 2]]));
});

/** Rows of 100 pixels, one below the other: jsdom has no layout of its own. */
function layOut() {
  const rows = within(screen.getByRole('list', { name: 'Download queue' })).getAllByRole('listitem');
  for (const [at, row] of rows.entries()) {
    vi.spyOn(row, 'getBoundingClientRect').mockReturnValue({ top: at * 100, bottom: at * 100 + 100 } as DOMRect);
  }
}

const at = (clientY: number) => ({ pointerId: 1, button: 0, clientY });

it('drops a dragged job where the line is', async () => {
  const reorder = await open();
  layOut();

  fireEvent.pointerDown(handle(1), at(50));
  fireEvent.pointerMove(handle(1), at(260));
  expect(document.querySelector('[data-drop-line]')).not.toBeNull();
  expect(episodes()).toEqual(['1', '2', '3']);
  fireEvent.pointerUp(handle(1), at(260));

  await waitFor(() => expect(sent(reorder)).toEqual([[2, 3, 1]]));
  expect(document.querySelector('[data-drop-line]')).toBeNull();
});

it('neither scrolls nor moves for a press near the edge that stays where it is', async () => {
  const reorder = await open();
  layOut();
  const main = screen.getByRole('main');
  vi.spyOn(main, 'getBoundingClientRect').mockReturnValue({ top: 0, bottom: 300 } as DOMRect);
  const scrollBy = vi.fn();
  main.scrollBy = scrollBy;
  vi.useFakeTimers();

  fireEvent.pointerDown(handle(1), at(290));
  // A hand does not hold quite still.
  fireEvent.pointerMove(handle(1), at(292));
  vi.advanceTimersByTime(500);
  expect(document.querySelector('[data-drop-line]')).toBeNull();
  expect(scrollBy).not.toHaveBeenCalled();

  fireEvent.pointerMove(handle(1), at(280));
  vi.advanceTimersByTime(100);
  expect(scrollBy).toHaveBeenCalled();
  fireEvent.keyDown(handle(1), { key: 'Escape' });
  vi.useRealTimers();
  expect(sent(reorder)).toEqual([]);
});

it('drops nothing after Escape, and stays on the screen', async () => {
  const reorder = await open();
  layOut();

  fireEvent.pointerDown(handle(1), at(50));
  fireEvent.pointerMove(handle(1), at(260));
  await userEvent.keyboard('{Escape}');
  fireEvent.pointerUp(handle(1), at(260));

  expect(document.querySelector('[data-drop-line]')).toBeNull();
  expect(sent(reorder)).toEqual([]);
  expect(screen.getByRole('heading', { level: 1, name: 'Downloads' })).toBeDefined();
});

it.each([
  [10, 0],
  [60, 1],
  [160, 2],
  [999, 2],
])('takes a pointer at %d for the gap %d', (y, insert) => {
  const rows = [
    { index: 1, top: 100, bottom: 200 },
    { index: 0, top: 0, bottom: 100 },
  ];

  expect(dropAt(rows, y).insert).toBe(insert);
});

it('works out the new place and order', () => {
  expect([placeFor(0, 3), placeFor(2, 0), placeFor(1, 1), placeFor(1, 2)]).toEqual([2, 0, 1, 1]);
  const order = [1, 2, 3];
  expect(moved(order, 1, 9)).toEqual([2, 3, 1]);
  expect(moved(order, 1, -1)).toBe(order);
  expect(moved(order, 7, 0)).toBe(order);
});
