// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../../api/mocks';
import { foundFixture } from '../../api/mocks/rows';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
});

const field = () => screen.findByRole<HTMLInputElement>('searchbox', { name: 'Search' });
const gone = () => waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
const group = (name: string) => screen.findByRole('region', { name });
const named = (region: HTMLElement) =>
  within(region)
    .getAllByRole('link')
    .map((link) => link.textContent);

async function open(names: ScenarioName[] = [], more: Answers = {}) {
  const { answers, player, pictures, setup } = scenario(names);
  installMocks({ ...answers, ...more }, player, pictures, setup);
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });
  fireEvent.keyDown(document.body, { key: 'k', ctrlKey: true });
  const input = await field();
  await waitFor(() => expect(document.activeElement).toBe(input));
  return router;
}

it('groups what it finds, each show once, and goes to one with the search kept', async () => {
  const kept = vi.fn();
  const router = await open([], { history_record_search: ({ query }) => (kept(query), null) });
  const user = userEvent.setup();

  await user.type(await field(), 'lantern');
  const disk = named(await group('On disk'));
  const makers = await group('Studios and people');
  const anilist = named(await group('AniList'));
  expect(disk[0]).toContain('The Lantern Keeper');
  expect(anilist.filter((name) => disk.includes(name))).toEqual([]);
  expect(anilist.at(-1)).toBe('All results for “lantern”');
  expect(within(makers).getByText('Lantern Works')).toBeTruthy();
  expect(within(makers).getByText('Ada Lanternfield')).toBeTruthy();
  await expectAccessible();

  await user.click(within(await group('On disk')).getAllByRole('link')[0]);
  await gone();
  expect(router.state.location.pathname).toMatch(/^\/show\/\d+$/);
  expect(kept).toHaveBeenCalledWith('lantern');
});

it('opens Browse with the words on Enter, and with a studio that is picked', async () => {
  const router = await open();
  const user = userEvent.setup();

  await user.type(await field(), 'lantern{Enter}');
  await gone();
  expect(router.state.location.search).toBe('?q=lantern');

  await act(() => Promise.resolve(fireEvent.keyDown(document.body, { key: 'k', ctrlKey: true })));
  // Each time it begins empty.
  expect((await field()).value).toBe('');
  await user.type(await field(), 'works');
  await user.click(await screen.findByRole('link', { name: /Lantern Works/ }));
  expect(router.state.location.search).toBe('?studio=45-Lantern+Works');
});

it('opens the page of a person on AniList', async () => {
  const outside = vi.fn();
  await open([], { app_open_external: ({ url }) => (outside(url), null) });
  const user = userEvent.setup();

  await user.type(await field(), 'mori');
  await user.click(await screen.findByRole('button', { name: /Hana Mori/ }));

  expect(outside).toHaveBeenCalledWith('https://anilist.co/staff/12');
});

it('asks AniList once for each pause of the keys', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const asked = vi.fn((text: string) => foundFixture(text));
  await open([], { catalog_search: ({ text }) => asked(String(text)) });
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });

  await user.type(await field(), 'lan');
  await user.type(await field(), 'tern');
  expect(asked).not.toHaveBeenCalled();
  await act(() => vi.advanceTimersByTimeAsync(250));
  expect(asked.mock.calls).toEqual([['lantern']]);

  await user.type(await field(), '{Backspace}');
  await act(() => vi.advanceTimersByTimeAsync(250));
  expect(asked.mock.calls).toEqual([['lantern'], ['lanter']]);
});

it('shows the last search when an earlier one is answered after it', async () => {
  const answers = new Map<string, () => void>();
  await open([], {
    catalog_search: ({ text }) =>
      new Promise((resolve) => answers.set(String(text), () => resolve(foundFixture(String(text))))),
  });
  const user = userEvent.setup();

  await user.type(await field(), 'works');
  await waitFor(() => expect(answers.has('works')).toBe(true));
  await user.clear(await field());
  await user.type(await field(), 'mori');
  await waitFor(() => expect(answers.has('mori')).toBe(true));
  await act(async () => answers.get('mori')!());
  await act(async () => answers.get('works')!());

  expect(await screen.findByText('Hana Mori')).toBeTruthy();
  expect(screen.queryByText('Lantern Works')).toBeNull();
});

it('goes through the results with the arrows, and back into the field', async () => {
  await open([], { catalog_search: () => ({ shows: [], studios: [], people: [] }) });
  const user = userEvent.setup();

  await user.type(await field(), 'hist');
  await group('Pages and actions');
  const links = screen.getAllByRole('link');
  expect(links.map((link) => link.textContent)).toEqual(['All results for “hist”', 'History']);

  await user.keyboard('{ArrowDown}{ArrowDown}');
  expect(document.activeElement).toBe(links[1]);
  await user.keyboard('{ArrowDown}');
  expect(document.activeElement).toBe(links[1]);
  await user.keyboard('{ArrowUp}{ArrowUp}');
  expect(document.activeElement).toBe(await field());
  await user.keyboard('{Escape}');
  await gone();
});

it('does what an action says', async () => {
  const add = vi.fn(() => null);
  await open([], { local_root_add: add });
  const user = userEvent.setup();

  await user.type(await field(), 'add f');
  await user.click(await screen.findByRole('button', { name: 'Add folder' }));

  await gone();
  await waitFor(() => expect(add).toHaveBeenCalledTimes(1));
});

it('offers what was searched before, and forgets one of them or all', async () => {
  const router = await open();
  const user = userEvent.setup();
  const recent = await screen.findByRole('region', { name: 'Recent searches' });
  expect(named(recent)).toEqual(['lantern', 'paper harbour']);
  await expectAccessible();

  await user.click(within(recent).getByRole('button', { name: 'Remove “lantern” from recent searches' }));
  await waitFor(() => expect(named(recent)).toEqual(['paper harbour']));
  await user.click(within(recent).getByRole('link', { name: 'paper harbour' }));
  await gone();
  expect(router.state.location.search).toBe('?q=paper+harbour');

  fireEvent.keyDown(document.body, { key: 'k', ctrlKey: true });
  await user.click(await screen.findByRole('button', { name: 'Clear all' }));
  await user.click(await screen.findByRole('button', { name: 'Clear searches' }));
  expect(await screen.findByText('Type a title, a studio, a person or a page of Moonreel.')).toBeTruthy();
});

it('still finds what is here while AniList cannot be reached', async () => {
  await open(['offline']);
  const user = userEvent.setup();

  await user.type(await field(), 'lantern');

  expect(named(await group('On disk')).length).toBeGreaterThan(0);
  const anilist = await group('AniList');
  await waitFor(() => expect(within(anilist).getAllByText(/\w/).length).toBeGreaterThan(1));
  expect(named(anilist)).toEqual(['All results for “lantern”']);
  await expectAccessible();
});

it('opens on Y, and leaves Y alone while a dialog is open', async () => {
  installMocks();
  openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });
  const press = () => act(() => emit('moonreel://input/gamepad', { action: 'y', pressed: true, repeat: false }));

  await press();
  const input = await field();
  await userEvent.setup().type(input, 'tide');
  await press();

  expect(input.value).toBe('tide');
  expect(screen.getAllByRole('dialog')).toHaveLength(1);
});
