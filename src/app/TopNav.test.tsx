// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../api/mocks';
import { useScanStore } from '../features/local/scanStore';
import { openApp } from '../test/app';
import { expectAccessible } from '../test/axe';
import { pressPad } from '../test/pad';

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

it('has every page in one menu for a narrow window, with the current one marked', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await user.click(screen.getByRole('button', { name: 'Menu' }));
  const menu = await screen.findByRole('menu');
  const items = within(menu).getAllByRole('menuitem');
  expect(items.map((item) => item.textContent)).toEqual([
    'Home',
    'My Library',
    'Browse',
    'Schedule',
    'My List',
    'History',
  ]);
  expect(items.filter((item) => item.getAttribute('aria-current') === 'page')).toEqual([items[5]]);
  await expectAccessible();
  await user.click(items[3]);

  const heading = await screen.findByRole('heading', { level: 1, name: 'Schedule' });
  expect(router.state.location.pathname).toBe('/schedule');
  // The menu gives the focus back as it closes, and the new screen has it by then.
  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
  expect(document.activeElement).toBe(heading);
});

it('is steered with the keys alone, and gives the focus back when nothing was picked', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });
  const menu = screen.getByRole('button', { name: 'Menu' });

  act(() => menu.focus());
  await user.keyboard('{Enter}');
  await screen.findByRole('menu');
  await user.keyboard('{Escape}');
  await waitFor(() => expect(document.activeElement).toBe(menu));

  await user.keyboard('{Enter}');
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('menuitem', { name: 'Home' })));
  await user.keyboard('{ArrowDown}{Enter}');
  await waitFor(() => expect(router.state.location.pathname).toBe('/library'));
});

it('leads to the accounts from the menu at its end', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await user.click(screen.getByRole('button', { name: 'Accounts and settings' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Accounts' }));

  await screen.findByRole('heading', { level: 2, name: 'Trackers' });
});

it('is clear over a picture at the top of the page, and solid once that has scrolled or is gone', async () => {
  let see: (isIntersecting: boolean) => void = () => {};
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(tell: (entries: { isIntersecting: boolean }[]) => void) {
        see = (isIntersecting) => tell([{ isIntersecting }]);
      }
      observe() {}
      disconnect() {}
    },
  );
  installMocks();
  const router = openApp('/show/1');
  await screen.findByRole('heading', { level: 1, name: 'The Lantern Keeper' });
  const bar = screen.getByRole('navigation', { name: 'Main' });
  expect(bar.dataset.overArt).toBeUndefined();

  act(() => see(true));
  expect(bar.dataset.overArt).toBe('true');
  act(() => see(false));
  expect(bar.dataset.overArt).toBeUndefined();

  act(() => see(true));
  await act(() => router.navigate('/history'));
  await screen.findByRole('heading', { level: 1, name: 'History' });
  expect(bar.dataset.overArt).toBeUndefined();
});

it('goes to the page beside it on the shoulder buttons of a controller, around the ends', async () => {
  installMocks();
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await pressPad('rb');
  await waitFor(() => expect(router.state.location.pathname).toBe('/'));
  await pressPad('lb');
  await waitFor(() => expect(router.state.location.pathname).toBe('/history'));
  await pressPad('lb');
  await waitFor(() => expect(router.state.location.pathname).toBe('/watchlist'));
});

it('marks My Library while a scan runs, and has no more items for it', async () => {
  installMocks();
  openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });
  const bar = screen.getByRole('navigation', { name: 'Main' });
  const controls = () => [...bar.querySelectorAll('a, button')].map((control) => control.textContent);
  const before = controls();

  act(() => useScanStore.setState({ lasting: true }));

  const mark = within(bar).getByTestId('scanning');
  expect(mark.closest('a')?.textContent).toBe('My Library');
  expect(controls()).toEqual(before);
  act(() => useScanStore.setState({ lasting: false }));
  expect(within(bar).queryByTestId('scanning')).toBeNull();
});
