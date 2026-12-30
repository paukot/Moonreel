// SPDX-License-Identifier: GPL-3.0-or-later
import { QueryClientProvider } from '@tanstack/react-query';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter } from 'react-router';
import { RouterProvider } from 'react-router/dom';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../api/mocks';
import { Button } from '../components/ui/Button';
import { Dialog } from '../components/ui/Dialog';
import { showToast } from '../components/ui/toasts';
import { openApp } from '../test/app';
import { createQueryClient } from './queryClient';
import { useShortcuts } from './useShortcuts';

afterEach(() => clearMocks());

const heading = (name: string) => screen.findByRole('heading', { level: 1, name });
/** The field of the search that lies over the page. */
const search = () => screen.findByRole('searchbox', { name: 'Search' });
const noSearch = () => expect(screen.queryByRole('searchbox', { name: 'Search' })).toBeNull();
/** Has it open, with the focus in its field. */
async function openSearch() {
  fireEvent.keyDown(document.body, { key: 'k', ctrlKey: true });
  const field = await search();
  await waitFor(() => expect(document.activeElement).toBe(field));
  return field;
}

/** The app at `path`, with the schedule behind it in the history. */
async function openOver(path: string, name: string) {
  installMocks();
  const router = openApp();
  await heading('Schedule');
  await act(() => router.navigate(path));
  await heading(name);
  return router;
}

const back = () => {
  fireEvent.mouseDown(document.activeElement ?? document.body, { button: 3 });
  fireEvent.mouseUp(document.activeElement ?? document.body, { button: 3 });
};

it('closes a focused toast with Escape and stays on the screen', async () => {
  const user = userEvent.setup();
  const router = await openOver('/history', 'History');
  act(() => {
    showToast({ level: 'info', message: 'Saved' });
  });
  const toast = await screen.findByRole('dialog', { name: 'Saved' });
  act(() => toast.focus());

  await user.keyboard('{Escape}');

  await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Saved' })).toBeNull());
  expect(router.state.location.pathname).toBe('/history');
});

it.each(['Dialog', 'Menu'])('keeps the screen under an open %s: no search, Back closes it', async (section) => {
  const user = userEvent.setup();
  const router = await openOver('/dev/gallery', 'Gallery');
  const layer = section === 'Dialog' ? 'dialog' : 'menu';
  const opener = screen.getByRole('heading', { name: section }).parentElement?.querySelector('button');
  if (!opener) throw new Error(`no opener below ${section}`);

  for (const goBack of [() => user.keyboard('{Alt>}{ArrowLeft}{/Alt}'), () => Promise.resolve(back())]) {
    await user.click(opener);
    const open = await screen.findByRole(layer);
    await waitFor(() => expect(open.contains(document.activeElement)).toBe(true));

    await user.keyboard('/');
    await user.keyboard('{Control>}k{/Control}');
    await user.keyboard('{Alt>}{ArrowRight}{/Alt}');
    noSearch();
    expect(open.contains(document.activeElement)).toBe(true);

    await goBack();

    await waitFor(() => expect(screen.queryByRole(layer)).toBeNull());
    expect(router.state.location.pathname).toBe('/dev/gallery');
  }
});

function BusyScreen() {
  useShortcuts();
  return (
    <Dialog open busy title="Clearing history" actions={<Button>Stop</Button>}>
      Wait.
    </Dialog>
  );
}

it('does not leave a screen under a dialog that is busy', async () => {
  const user = userEvent.setup();
  const router = createMemoryRouter(
    [
      { path: '/', element: null },
      { path: '/busy', Component: BusyScreen },
    ],
    { initialEntries: ['/', '/busy'], initialIndex: 1 },
  );
  render(
    <QueryClientProvider client={createQueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  const dialog = await screen.findByRole('dialog');
  await waitFor(() => expect(dialog.contains(document.activeElement)).toBe(true));

  await user.keyboard('{Escape}');
  await user.keyboard('{Alt>}{ArrowLeft}{/Alt}');
  await act(async () => back());

  expect(router.state.location.pathname).toBe('/busy');
  expect(within(dialog).getByRole('button', { name: 'Stop' })).toBeTruthy();
});

it('leaves Alt and the arrows to a text field, where they move the caret', async () => {
  const router = await openOver('/browse', 'Browse');
  const field = screen.getByRole('searchbox', { name: 'Search the catalog' });
  act(() => field.focus());

  // True when nothing cancelled the key, so the field gets to use it.
  expect(fireEvent.keyDown(field, { key: 'ArrowLeft', altKey: true })).toBe(true);
  expect(fireEvent.keyDown(field, { key: 'ArrowRight', altKey: true })).toBe(true);
  await act(() => Promise.resolve());

  expect(router.state.location.pathname).toBe('/browse');
});

it('opens the search on Ctrl+K with Caps Lock on', async () => {
  await openOver('/history', 'History');

  fireEvent.keyDown(document.body, { key: 'K', ctrlKey: true });

  expect(await search()).toBeTruthy();
});

it('leaves Escape to an input method that is composing, which cancels its own text', async () => {
  await openOver('/browse', 'Browse');
  const field = screen.getByRole('searchbox', { name: 'Search the catalog' });
  act(() => field.focus());

  expect(fireEvent.keyDown(field, { key: 'Escape', isComposing: true })).toBe(true);
  expect(document.activeElement).toBe(field);
});

it('goes to the pages of the bar on Ctrl and their number', async () => {
  const user = userEvent.setup();
  const router = await openOver('/history', 'History');

  await user.keyboard('{Control>}1{/Control}');
  await waitFor(() => expect(router.state.location.pathname).toBe('/'));
  await user.keyboard('{Control>}2{/Control}');
  await waitFor(() => expect(router.state.location.pathname).toBe('/library'));
  await user.keyboard('{Control>}3{/Control}');
  await waitFor(() => expect(router.state.location.pathname).toBe('/browse'));
  await user.keyboard('{Control>}4{/Control}');
  await waitFor(() => expect(router.state.location.pathname).toBe('/schedule'));
  await user.keyboard('{Control>}5{/Control}');
  await waitFor(() => expect(router.state.location.pathname).toBe('/watchlist'));
  await user.keyboard('{Control>}6{/Control}');
  await waitFor(() => expect(router.state.location.pathname).toBe('/history'));
});

it('fills the screen on F11 and gives it back, from a text field too', async () => {
  const set = vi.fn();
  let full = false;
  installMocks({
    'plugin:window|is_fullscreen': () => full,
    'plugin:window|set_fullscreen': ({ value }) => {
      full = value === true;
      set(full);
      return null;
    },
  });
  const user = userEvent.setup();
  openApp();
  await heading('Schedule');
  await openSearch();

  await user.keyboard('{F11}');
  await waitFor(() => expect(set).toHaveBeenLastCalledWith(true));
  await user.keyboard('{F11}');
  await waitFor(() => expect(set).toHaveBeenLastCalledWith(false));
});

it('takes the digits by where the key is, on a layout that writes something else there', async () => {
  const router = await openOver('/history', 'History');

  fireEvent.keyDown(document.body, { key: '&', code: 'Digit1', ctrlKey: true });
  await heading('Home');
  fireEvent.keyDown(document.body, { key: 'é', code: 'Digit2', ctrlKey: true });
  await heading('My Library');
  fireEvent.keyDown(document.body, { key: '1', code: 'Numpad1', ctrlKey: true });
  await heading('Home');
  // Without Num Lock the keypad's 2 is an arrow.
  fireEvent.keyDown(document.body, { key: 'ArrowDown', code: 'Numpad2', ctrlKey: true });
  expect(router.state.location.pathname).toBe('/');
});

it('adds nothing to the history for the screen it already is on', async () => {
  const user = userEvent.setup();
  const router = await openOver('/', 'Home');

  await user.keyboard('{Control>}1{/Control}');

  expect(router.state.historyAction).toBe('REPLACE');
  await act(() => router.navigate(-1));
  expect(router.state.location.pathname).toBe('/schedule');
});

it('adds nothing to the history on the library screen either, by the keys or by the bar', async () => {
  const user = userEvent.setup();
  const router = await openOver('/', 'Home');
  await user.click(within(screen.getByRole('navigation')).getByRole('link', { name: 'My Library' }));
  await screen.findByRole('heading', { level: 1, name: 'My Library' });

  await user.keyboard('{Control>}2{/Control}');

  await act(() => router.navigate(-1));
  expect(router.state.location.pathname).toBe('/');
});
