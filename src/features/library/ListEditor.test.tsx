// @vitest-environment jsdom
// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { commands } from '../../api/commands';
import { installMocks, type Answers } from '../../api/mocks';
import { homeShowFixture } from '../../api/mocks/catalog';
import { libraryEntry } from '../../api/mocks/library';
import { settingsFixture } from '../../api/mocks/settings';
import { accountFixture } from '../../api/mocks/trackers';
import type { LibraryState } from '../../api/bindings/LibraryState';
import type { TrackerAccount } from '../../api/bindings/TrackerAccount';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { createQueryClient } from '../../app/queryClient';
import { play } from '../player/play';
import { editEntry, useListStore } from './listStore';

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

const SHOW = 33;
const TODAY = new Intl.DateTimeFormat('en-CA').format(new Date());

/** The editor of a show with 12 episodes, over a page that has nothing to do with it. */
async function edit(entry: LibraryState | null, more: Answers = {}) {
  const saved = vi.spyOn(commands, 'library_set_entry');
  installMocks({ library_entry: () => ({ show: homeShowFixture(SHOW), entry, advanced_scores: {} }), ...more });
  openApp('/history');
  act(() => editEntry(SHOW));
  const dialog = await screen.findByRole('dialog');
  return { user: userEvent.setup(), saved, dialog, found: within(dialog) };
}

const signedIn = (...accounts: TrackerAccount[]): Answers => ({ trackers_status: () => accounts });
const save = async ({ user, found }: Awaited<ReturnType<typeof edit>>) => {
  await user.click(found.getByRole('button', { name: 'Save' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
};
async function choose({ user, found }: Awaited<ReturnType<typeof edit>>, field: string, choice: string) {
  await user.click(found.getByRole('combobox', { name: field }));
  await user.click(await screen.findByRole('option', { name: choice }));
}

it('completes a show with its last episode, on the day it is', async () => {
  const editor = await edit(libraryEntry('watching', 11));
  await expectAccessible(editor.dialog);

  await editor.user.click(editor.found.getByRole('button', { name: 'One more episode' }));

  expect(editor.found.getByRole('combobox', { name: 'Status' }).textContent).toContain('Completed');
  expect(editor.found.getByRole<HTMLButtonElement>('button', { name: 'One more episode' }).disabled).toBe(true);
  await save(editor);
  expect(editor.saved.mock.calls).toEqual([[SHOW, { status: 'completed', progress: 12, finished_on: TODAY }]]);
});

it('counts a rewatch with its last episode', async () => {
  const kept = { started_on: '2026-01-01', finished_on: '2026-02-01', rewatches: 1 };
  const editor = await edit(libraryEntry('rewatching', 11, kept));

  await editor.user.click(editor.found.getByRole('button', { name: 'One more episode' }));
  await save(editor);

  expect(editor.saved.mock.calls).toEqual([[SHOW, { status: 'completed', progress: 12, rewatches: 2 }]]);
});

it('begins a rewatch at the first episode', async () => {
  const editor = await edit(libraryEntry('completed', 12));

  await choose(editor, 'Status', 'Rewatching');

  expect(editor.found.getByRole<HTMLInputElement>('spinbutton', { name: 'Episodes watched' }).value).toBe('0');
  await save(editor);
  expect(editor.saved.mock.calls).toEqual([[SHOW, { status: 'rewatching', progress: 0 }]]);
});

it('takes back the first episode with a change of mind', async () => {
  const editor = await edit(libraryEntry('completed', 12));

  await choose(editor, 'Status', 'Rewatching');
  await choose(editor, 'Status', 'Paused');

  await save(editor);
  expect(editor.saved.mock.calls).toEqual([[SHOW, { status: 'paused' }]]);
});

it('adds a show that is on no list, with what is said of it', async () => {
  const editor = await edit(null);

  expect(screen.getByRole('dialog', { name: 'Add to My List' })).toBe(editor.dialog);
  expect(editor.found.queryByRole('button', { name: 'Remove from My List' })).toBeNull();
  await editor.user.click(editor.found.getByRole('checkbox', { name: 'With the family' }));
  await editor.user.type(editor.found.getByRole('textbox', { name: 'New collection' }), 'Winter{Enter}');
  expect(editor.found.getByRole<HTMLInputElement>('checkbox', { name: 'Winter' }).getAttribute('aria-checked')).toBe(
    'true',
  );
  await save(editor);

  expect(editor.saved.mock.calls).toEqual([[SHOW, { status: 'planning', collections: ['With the family', 'Winter'] }]]);
});

it('has what only a tracker knows of once it is connected', async () => {
  const none = await edit(libraryEntry('watching'));
  expect(none.found.queryByRole('checkbox', { name: /^Private/ })).toBeNull();
  expect(none.found.queryByRole('textbox', { name: 'Tags' })).toBeNull();
  expect(none.found.getByText('Kept only on this computer.')).toBeTruthy();
});

it('sends what is private, the priority and the tags', async () => {
  const editor = await edit(libraryEntry('watching'), {
    ...signedIn(accountFixture('anilist'), accountFixture('mal')),
    settings_get_all: () => ({ ...settingsFixture, 'trackers.sync_notes': true }),
  });
  await expectAccessible(editor.dialog);
  expect(await editor.found.findByText('Sent to AniList and MyAnimeList.')).toBeTruthy();

  await editor.user.click(editor.found.getByRole('checkbox', { name: /^Private/ }));
  await editor.user.click(editor.found.getByRole('checkbox', { name: /^Hide/ }));
  await choose(editor, 'Priority', 'High');
  await editor.user.type(editor.found.getByRole('textbox', { name: 'Tags' }), 'sea, , ferry,sea');
  await save(editor);

  expect(editor.saved.mock.calls).toEqual([
    [SHOW, { private: true, hidden_from_status_lists: true, priority: 2, tags: ['ferry', 'sea'] }],
  ]);
});

it('takes a score the way the account writes it', async () => {
  const editor = await edit(
    libraryEntry('watching'),
    signedIn({ ...accountFixture('anilist'), score_format: 'stars' }),
  );

  await editor.user.click(await editor.found.findByRole('radio', { name: '4' }));
  await save(editor);

  expect(editor.saved.mock.calls).toEqual([[SHOW, { score: 70 }]]);
});

it('shows the parts of a score on AniList', async () => {
  const { dialog } = await edit(null, {
    library_entry: () => ({
      show: homeShowFixture(SHOW),
      entry: libraryEntry('watching', 0, { score: 80 }),
      advanced_scores: { Story: 85, Music: 0 },
    }),
  });

  expect(dialog.textContent).toContain('Story 85');
  expect(dialog.textContent).not.toContain('Music');
});

it('takes a show off the lists, and off the trackers when told to', async () => {
  const removed = vi.spyOn(commands, 'library_remove');
  const { user, found } = await edit(libraryEntry('watching'), signedIn(accountFixture('anilist')));

  await user.click(found.getByRole('button', { name: 'Remove from My List' }));
  const asked = await screen.findByRole('dialog', { name: 'Remove from My List?' });
  await user.click(await within(asked).findByRole('checkbox', { name: 'Also remove it from AniList' }));
  await user.click(within(asked).getByRole('button', { name: 'Remove from My List' }));

  await waitFor(() => expect(removed).toHaveBeenCalledWith(SHOW, { forget_progress: false, also_on_trackers: true }));
});

it('says why an entry could not be read, and opens nothing', async () => {
  installMocks({ library_entry: () => Promise.reject({ code: 'storage.io', retryable: true }) });
  openApp('/history');
  act(() => editEntry(SHOW));

  expect(await screen.findAllByText('Data not accessible')).not.toEqual([]);
  expect(screen.queryByRole('dialog')).toBeNull();
});

const wish = { show: { anilist: SHOW }, title: 'Winter Ferry', episode: '3', mode: 'sub' as const };

function playCompleted() {
  const played = vi.fn(() => 1);
  const { saved } = { saved: vi.spyOn(commands, 'library_set_entry') };
  installMocks({
    player_play: played,
    library_entry: () => ({
      show: homeShowFixture(SHOW),
      entry: libraryEntry('completed', 12),
      advanced_scores: {},
    }),
  });
  openApp('/history');
  const client = createQueryClient();
  return { played, saved, start: () => act(() => play(client, wish, 'beginning')) };
}

it('asks whether a completed show is watched again, and plays it either way', async () => {
  const { played, saved, start } = playCompleted();
  const user = userEvent.setup();

  await start();
  const dialog = await screen.findByRole('dialog', { name: 'Watch again?' });
  await expectAccessible(dialog);
  expect(played).not.toHaveBeenCalled();
  await user.click(within(dialog).getByRole('button', { name: 'Watch again' }));

  await waitFor(() => expect(played).toHaveBeenCalledTimes(1));
  expect(saved.mock.calls).toEqual([[SHOW, { status: 'rewatching' }]]);
});

it('does not ask again about a show of which only an episode was wanted', async () => {
  const { played, saved, start } = playCompleted();
  const user = userEvent.setup();

  await start();
  await user.click(await screen.findByRole('button', { name: 'Just this episode' }));
  await waitFor(() => expect(played).toHaveBeenCalledTimes(1));
  await start();

  await waitFor(() => expect(played).toHaveBeenCalledTimes(2));
  expect(saved).not.toHaveBeenCalled();
  expect(useListStore.getState().again).toBeNull();
});

it('offers to rate a show that was just finished, once it is known to have no score', async () => {
  const entry = vi.fn(() => ({
    show: homeShowFixture(SHOW),
    entry: libraryEntry('completed', 12),
    advanced_scores: {},
  }));
  installMocks({ library_entry: entry });
  openApp('/history');
  const user = userEvent.setup();
  await screen.findByRole('heading', { level: 1 });

  await act(() => emit('moonreel://library/changed', { anilist_id: SHOW, finished: true }));
  const [rate] = await screen.findAllByRole('button', { name: 'Rate it' });
  await user.click(rate!);

  expect(await screen.findByRole('dialog', { name: 'Edit list entry' })).toBeTruthy();
});
