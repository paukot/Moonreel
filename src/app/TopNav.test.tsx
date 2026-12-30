// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { emit } from '@tauri-apps/api/event';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../api/mocks';
import { openApp } from '../test/app';
import { expectAccessible } from '../test/axe';

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

it('adds no history entry for the same search, so that Back leaves it', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp();
  await screen.findByRole('heading', { level: 1, name: 'Search' });
  const field = screen.getByRole('combobox', { name: 'Search' });

  await user.type(field, 'tide{Enter}');
  // The field knows the search once the page shows it.
  await screen.findByRole('heading', { level: 1, name: 'Results for “tide”' });
  await user.type(field, '{Enter}');
  await user.type(field, ' {Enter}');
  await act(() => router.navigate(-1));

  await waitFor(() => expect(router.state.location.search).toBe(''));
});

const searchField = async () => {
  await screen.findByRole('heading', { level: 1, name: 'Search' });
  return screen.getByRole<HTMLInputElement>('combobox', { name: 'Search' });
};

it('keeps what was typed when Escape leaves the field', async () => {
  installMocks({ history_recent_searches: () => [] });
  const user = userEvent.setup();
  openApp();
  const field = await searchField();

  await user.type(field, 'tide');
  await user.keyboard('{Escape}');

  expect(field.value).toBe('tide');
  expect(document.activeElement).not.toBe(field);
});

it('does not open the recent searches by itself once there are some', async () => {
  let made: string[] = [];
  installMocks({
    history_recent_searches: () => made,
    history_record_search: ({ query }) => {
      made = [String(query)];
      return null;
    },
  });
  const user = userEvent.setup();
  const router = openApp();

  await user.type(await searchField(), 'tide{Enter}');
  await screen.findByRole('heading', { level: 1, name: 'Results for “tide”' });
  await act(() => router.navigate('/search'));
  await screen.findByRole('region', { name: 'Recent searches' });

  expect(screen.queryByRole('listbox')).toBeNull();
});

it('has every page in one menu for a narrow window, with the current one marked', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });

  await user.click(screen.getByRole('button', { name: 'Browse' }));
  const menu = await screen.findByRole('menu');
  const items = within(menu).getAllByRole('menuitem');
  expect(items.map((item) => item.textContent)).toEqual([
    'Home',
    'My Library',
    'Discover',
    'Schedule',
    'Watchlist',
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
  const browse = screen.getByRole('button', { name: 'Browse' });

  act(() => browse.focus());
  await user.keyboard('{Enter}');
  await screen.findByRole('menu');
  await user.keyboard('{Escape}');
  await waitFor(() => expect(document.activeElement).toBe(browse));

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
  const press = (action: string) =>
    act(() => emit('moonreel://input/gamepad', { action, pressed: true, repeat: false }));

  await press('rb');
  await waitFor(() => expect(router.state.location.pathname).toBe('/'));
  await press('lb');
  await waitFor(() => expect(router.state.location.pathname).toBe('/history'));
  await press('lb');
  await waitFor(() => expect(router.state.location.pathname).toBe('/watchlist'));
});
