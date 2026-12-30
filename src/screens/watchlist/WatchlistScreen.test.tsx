// SPDX-License-Identifier: GPL-3.0-or-later
import { emit } from '@tauri-apps/api/event';
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { commands } from '../../api/commands';
import { installMocks, type Answers } from '../../api/mocks';
import { scenario, type ScenarioName } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
});

function open(name?: ScenarioName, more: Answers = {}) {
  const { answers, pictures } = scenario(name ? [name] : []);
  installMocks({ ...answers, ...more }, {}, pictures);
  return openApp('/watchlist');
}

const list = (name = 'Watching') => screen.findByRole('list', { name });
const items = async (name?: string) => within(await list(name)).getAllByRole('listitem');
/** The titles of the cards, in the order they are drawn. */
const titles = async (name?: string) =>
  (await items(name)).map((item) => within(item).getAllByRole('button')[0].textContent);
const card = async (title: string, name?: string) => within(await list(name)).getByRole('button', { name: title });
const tab = (name: RegExp) => screen.getByRole('tab', { name });
const menu = async (title: string) => {
  fireEvent.contextMenu(await card(title));
  const opened = await screen.findByRole('menu');
  // A key pressed earlier goes to the card.
  await waitFor(() => expect(opened.contains(document.activeElement)).toBe(true));
  return opened;
};
const sortBy = async (user: ReturnType<typeof userEvent.setup>, order: string) => {
  await user.click(screen.getByRole('button', { name: /^Sort:/ }));
  await user.click(await screen.findByRole('menuitemradio', { name: order }));
  await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());
};

it('shows the lists and the collections with their sizes, and the shows being watched', async () => {
  open();

  await list();
  expect(screen.getByRole('heading', { level: 1, name: 'My List' })).toBeTruthy();
  expect(screen.getAllByRole('tab').map((one) => one.textContent)).toEqual([
    'Watching 3',
    'Planning 1',
    'Completed 2',
    'Rewatching 0',
    'Paused 1',
    'Dropped 1',
    'Rainy days 2',
    'With the family 0',
  ]);
  const shown = await items();
  expect(shown.map((item) => item.textContent)).toEqual([
    expect.stringContaining('7 / 28 New episode'),
    expect.stringContaining('3 / ?'),
    expect.stringContaining('11 / 12'),
  ]);
  // A share is drawn only where the length is known.
  expect(shown.map((item) => within(item).queryByRole('progressbar') !== null)).toEqual([true, false, true]);
  await expectAccessible();
});

it('draws only what is near the view of a list of 1,840 shows', async () => {
  open('large');
  const user = userEvent.setup();
  await list();

  await user.click(tab(/^Completed 1,?840$/));

  const drawn = await items('Completed');
  expect(drawn[0].getAttribute('aria-setsize')).toBe('1840');
  expect(drawn.length).toBeLessThan(100);
});

it('changes the list by its tab, and by Ctrl+Tab in both directions', async () => {
  open();
  const user = userEvent.setup();
  await list();

  await user.click(tab(/^Completed/));
  expect(await titles('Completed')).toEqual([
    expect.stringContaining('One Night at the Mill'),
    expect.stringContaining('Winter Ferry'),
  ]);

  await user.keyboard('{Control>}{Tab}{Tab}{/Control}');
  expect(await titles('Paused')).toEqual([expect.stringContaining('Glass Orchard')]);
  expect(document.activeElement).toBe(tab(/^Paused/));
  await user.keyboard('{Control>}{Shift>}{Tab}{Tab}{Tab}{/Shift}{/Control}');
  expect(await titles('Planning')).toEqual([expect.stringContaining('Paper Harbour')]);
  // Around the end.
  await user.keyboard('{Control>}{Shift>}{Tab}{Tab}{Tab}{/Shift}{/Control}');
  expect(await titles('Rainy days')).toEqual([
    expect.stringContaining('Lamp and Ledger'),
    expect.stringContaining('Winter Ferry'),
  ]);
});

it('leaves Ctrl+Tab to an input method that composes', async () => {
  open();
  await list();
  const field = screen.getByRole('textbox', { name: 'Filter by title' });

  expect(fireEvent.keyDown(field, { key: 'Tab', ctrlKey: true, isComposing: true })).toBe(true);

  expect(tab(/^Watching/).getAttribute('aria-selected')).toBe('true');
});

it('shows the title of a row as a tooltip on focus, since the row may cut it', async () => {
  open();
  const user = userEvent.setup();
  await list();
  await user.click(screen.getByRole('radio', { name: 'List' }));
  await user.click(screen.getByRole('textbox', { name: 'Filter by title' }));
  await user.tab();
  expect(screen.getAllByText('Lamp and Ledger')).toHaveLength(1);

  await user.tab();
  await user.tab();

  expect(screen.getAllByText('Lamp and Ledger')).toHaveLength(2);
});

it('marks the next episode of a show in the table, and says how far it is then', async () => {
  const marked = vi.spyOn(commands, 'progress_set');
  open();
  const user = userEvent.setup();
  await list();
  await user.click(screen.getByRole('radio', { name: 'Table' }));
  await expectAccessible();

  await user.click(await screen.findByRole('button', { name: 'Mark episode 8 of Lamp and Ledger as watched' }));

  expect(marked).toHaveBeenCalledWith(31, ['8'], true);
  expect(await screen.findByRole('button', { name: 'Mark episode 9 of Lamp and Ledger as watched' })).toBeTruthy();
});

it('moves the shows that were chosen to another list at once', async () => {
  const moved = vi.spyOn(commands, 'library_set_statuses');
  open();
  const user = userEvent.setup();
  await list();

  await user.click(screen.getByRole('button', { name: 'Select' }));
  const bar = await screen.findByRole('group', { name: 'Selected shows' });
  expect(within(bar).getByRole<HTMLButtonElement>('button', { name: 'Move to' }).disabled).toBe(true);
  await user.click(screen.getByRole('checkbox', { name: /Lamp and Ledger/ }));
  await user.click(screen.getByRole('checkbox', { name: /Salt Road/ }));
  expect(within(bar).getByRole('status').textContent).toBe('2 selected');
  await expectAccessible();
  await user.click(within(bar).getByRole('button', { name: 'Move to' }));
  await user.click(await screen.findByRole('menuitem', { name: 'Paused' }));

  await waitFor(() => expect(tab(/^Paused/).textContent).toBe('Paused 3'));
  expect(moved).toHaveBeenCalledWith(expect.arrayContaining([31, 32]), 'paused');
  expect(screen.queryByRole('checkbox')).toBeNull();
});

it('asks before it takes the chosen shows off the list', async () => {
  const removed = vi.spyOn(commands, 'library_remove_many');
  open();
  const user = userEvent.setup();
  await list();
  await user.click(screen.getByRole('button', { name: 'Select' }));
  await user.click(await screen.findByRole('button', { name: 'Select all' }));

  await user.click(screen.getByRole('button', { name: 'Remove' }));
  const dialog = await screen.findByRole('dialog', { name: 'Remove 3 shows from My List?' });
  expect(removed).not.toHaveBeenCalled();
  await user.click(within(dialog).getByRole('button', { name: 'Remove' }));

  await screen.findByText('Nothing here yet');
  expect(removed.mock.calls[0]![0]).toHaveLength(3);
});

it('draws the shapes of the view that is loading', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const { library_list } = (await import('../../api/mocks/library')).libraryMock(() => {
    throw new Error('Not asked for.');
  });
  open(undefined, {
    library_list: (args) =>
      (args as { filter: { status: string } }).filter.status === 'watching'
        ? library_list(args)
        : new Promise(() => {}),
  });
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  await list();
  const rows = () => document.querySelectorAll('[aria-hidden="true"].h-11').length;
  const posters = () => document.querySelectorAll('[aria-hidden="true"].aspect-2\\/3').length;

  await user.click(screen.getByRole('radio', { name: 'List' }));
  await user.click(tab(/^Completed/));
  await act(() => vi.advanceTimersByTimeAsync(1_000));
  expect([rows() > 0, posters()]).toEqual([true, 0]);

  await user.click(screen.getByRole('radio', { name: 'Grid' }));
  expect([rows(), posters() > 0]).toEqual([0, true]);
});

it('orders by what is chosen, with what has no value last', async () => {
  open();
  const user = userEvent.setup();
  await list();
  // By the title's own element: a card also says its progress.
  const order = async () => (await items()).map((item) => item.querySelector('[id$="-title"]')?.textContent);

  expect(await order()).toEqual(['Lamp and Ledger', 'Salt Road', 'The Ninth Bell']);
  await sortBy(user, 'Title');
  expect(await order()).toEqual(['Lamp and Ledger', 'Salt Road', 'The Ninth Bell']);
  await sortBy(user, 'Score');
  expect(await order()).toEqual(['Lamp and Ledger', 'The Ninth Bell', 'Salt Road']);
  await sortBy(user, 'Progress');
  expect(await order()).toEqual(['The Ninth Bell', 'Lamp and Ledger', 'Salt Road']);
  await sortBy(user, 'Date added');
  expect(await order()).toEqual(['Lamp and Ledger', 'Salt Road', 'The Ninth Bell']);
  expect(screen.getByRole('button', { name: 'Sort: Date added' })).toBeTruthy();
});

it('keeps the titles that hold what was typed, and offers to clear the field', async () => {
  open();
  const user = userEvent.setup();
  await list();
  const field = screen.getByRole('textbox', { name: 'Filter by title' });

  // Said to a screen reader, which is not looking at the list.
  const said = () => screen.getAllByRole('status').map((region) => region.textContent);
  expect(said()).not.toContain('3 shows');

  await user.type(field, 'SÁLT');
  expect(await titles()).toEqual([expect.stringContaining('Salt Road')]);
  expect(said()).toContain('1 show');

  await user.type(field, 'zz');
  expect(said()).toContain('No show on this list matches.');
  await user.click(screen.getByRole('button', { name: 'Clear filters' }));
  expect(said()).not.toContain('No show on this list matches.');
  expect(await items()).toHaveLength(3);
  expect(document.activeElement).toBe(field);
});

it('shows the score, the progress and the dates in the list view', async () => {
  open();
  const user = userEvent.setup();
  await list();
  await user.click(tab(/^Completed/));
  await user.click(screen.getByRole('radio', { name: 'List' }));

  const rows = await items('Completed');
  const name = /^Winter Ferry.*Score: 9.*Progress: 24 \/ 24.*Started: Aug 1, 2026.*Finished: Sep 12, 2026$/;
  expect(within(rows[1]).getByRole('button', { name })).toBeTruthy();
  // What is not known is not read.
  expect(within(rows[0]).getByRole('button', { name: /^One Night at the Mill.*Progress: 1 \/ 1$/ })).toBeTruthy();
  await expectAccessible();

  await user.click(screen.getByRole('button', { name: 'Options for Winter Ferry' }));
  expect(await screen.findByRole('menuitem', { name: 'Edit list entry…' })).toBeTruthy();
});

it('opens the page of a card, and plays its next episode from its menu', async () => {
  const play = vi.fn(() => 1);
  const router = open(undefined, { player_play: play });
  const user = userEvent.setup();

  await user.click(within(await menu('Lamp and Ledger')).getByRole('menuitem', { name: 'Play next episode' }));
  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  expect(play.mock.calls[0]).toEqual([
    { request: expect.objectContaining({ show: { anilist: 31 }, episode: '8', mode: 'sub', start: 'resume' }) },
  ]);

  // The source was not seen to have another of this one.
  const none = await menu('The Ninth Bell');
  expect(within(none).queryByRole('menuitem', { name: 'Play next episode' })).toBeNull();
  await user.keyboard('{Escape}');

  await user.click(await card('Salt Road'));
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/32'));
});

it('moves a show to another list from its menu, and gives the focus to a neighbour', async () => {
  open();
  const user = userEvent.setup();
  (await card('Salt Road')).focus();

  await user.keyboard('{Shift>}{F10}{/Shift}');
  await user.click(await screen.findByRole('menuitemradio', { name: 'Paused' }));

  await waitFor(async () => expect(await items()).toHaveLength(2));
  await waitFor(async () => expect(document.activeElement).toBe(await card('The Ninth Bell')));
  expect(tab(/^Watching/).textContent).toBe('Watching 2');
  expect(tab(/^Paused/).textContent).toBe('Paused 2');
});

it('asks before removing a show, and forgets its progress only when told to', async () => {
  const removed = vi.spyOn(commands, 'library_remove');
  open();
  const user = userEvent.setup();

  await user.click(within(await menu('Salt Road')).getByRole('menuitem', { name: 'Remove from My List' }));
  const dialog = await screen.findByRole('dialog', { name: 'Remove from My List?' });
  expect(dialog.textContent).toContain('Salt Road leaves your list.');
  await expectAccessible(dialog);
  await user.click(within(dialog).getByRole('button', { name: 'Cancel' }));
  await waitFor(async () => expect(document.activeElement).toBe(await card('Salt Road')));
  expect(removed).not.toHaveBeenCalled();

  await user.click(within(await menu('Salt Road')).getByRole('menuitem', { name: 'Remove from My List' }));
  await user.click(await screen.findByRole('checkbox', { name: 'Also forget watched episodes and resume positions' }));
  await user.click(screen.getByRole('button', { name: 'Remove from My List' }));

  await waitFor(async () => expect(await items()).toHaveLength(2));
  expect(removed).toHaveBeenCalledWith(32, { forget_progress: true, also_on_trackers: false });
  await waitFor(async () => expect(document.activeElement).toBe(await card('The Ninth Bell')));
});

it('saves only what was changed in the list editor', async () => {
  const saved = vi.spyOn(commands, 'library_set_entry');
  open();
  const user = userEvent.setup();

  await user.click(within(await menu('Lamp and Ledger')).getByRole('menuitem', { name: 'Edit list entry…' }));
  const dialog = await screen.findByRole('dialog', { name: 'Edit list entry' });
  expect(within(dialog).getByText('8 out of 10')).toBeTruthy();
  expect(within(dialog).getByLabelText<HTMLInputElement>('Started').value).toBe('2026-11-02');
  await expectAccessible(dialog);

  // Half a step up.
  within(dialog).getByRole('slider', { name: 'Score' }).focus();
  await user.keyboard('{ArrowRight}');
  expect(within(dialog).getByText('8.5 out of 10')).toBeTruthy();
  await user.type(within(dialog).getByRole('textbox', { name: 'Notes' }), 'The lighthouse.');
  await user.click(within(dialog).getByRole('button', { name: 'Save' }));

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(saved.mock.calls).toEqual([[31, { score: 85, notes: 'The lighthouse.' }]]);
  await waitFor(async () => expect(document.activeElement).toBe(await card('Lamp and Ledger')));
});

it('takes a score away, and says which field it cannot read', async () => {
  const saved = vi.spyOn(commands, 'library_set_entry');
  open();
  const user = userEvent.setup();
  await user.click(within(await menu('Lamp and Ledger')).getByRole('menuitem', { name: 'Edit list entry…' }));
  const dialog = await screen.findByRole('dialog');
  const rewatches = within(dialog).getByRole('spinbutton', { name: 'Times rewatched' });

  await user.click(within(dialog).getByRole('checkbox', { name: 'No score' }));
  await user.clear(rewatches);
  await user.type(rewatches, '1.5');
  fireEvent.change(within(dialog).getByLabelText('Started'), { target: { value: '' } });
  await user.click(within(dialog).getByRole('button', { name: 'Save' }));
  expect(within(dialog).getByRole('alert').textContent).toContain('Write a whole number from 0 to 9999.');
  expect(saved).not.toHaveBeenCalled();

  await user.clear(rewatches);
  await user.type(rewatches, '2');
  await user.click(within(dialog).getByRole('button', { name: 'Save' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(saved.mock.calls).toEqual([[31, { score: null, started_on: null, rewatches: 2 }]]);
});

/** Opens the list editor of a show of the list. */
const scoring = async (user: ReturnType<typeof userEvent.setup>, title: string) => {
  await user.click(within(await menu(title)).getByRole('menuitem', { name: 'Edit list entry…' }));
  return screen.findByRole('dialog', { name: 'Edit list entry' });
};
const save = (dialog: HTMLElement) => within(dialog).getByRole('button', { name: 'Save' });

it.each(['Started', 'Finished'])('says that half a date in an empty "%s" is not one', async (label) => {
  const saved = vi.spyOn(commands, 'library_set_entry');
  open();
  const user = userEvent.setup();
  const dialog = await scoring(user, 'Salt Road');
  const field = within(dialog).getByLabelText<HTMLInputElement>(label);
  expect(field.value).toBe('');
  // Some parts of a date filled in: the field still gives no text, and so tells of no change.
  Object.defineProperty(field, 'validity', { value: { badInput: true } });

  await user.click(save(dialog));

  expect(within(dialog).getByRole('alert').textContent).toContain('Write a full date, or clear the field.');
  expect(saved).not.toHaveBeenCalled();
});

it('stays open with what was typed until the save has worked', async () => {
  let fail = () => {};
  const saved = vi.fn(
    () =>
      new Promise((_, reject) => {
        fail = () => reject({ code: 'storage.io', retryable: true });
      }),
  );
  open(undefined, { library_set_entry: saved });
  const user = userEvent.setup();
  const dialog = await scoring(user, 'Salt Road');
  const notes = within(dialog).getByRole<HTMLTextAreaElement>('textbox', { name: 'Notes' });
  await user.type(notes, 'The tide tables.');

  save(dialog).focus();
  await user.keyboard('{Enter}{Enter}');

  await waitFor(() => expect(save(dialog).getAttribute('aria-busy')).toBe('true'));
  expect(saved).toHaveBeenCalledTimes(1);

  await act(async () => fail());

  // In the dialog: a toast would lie under it, and a click to dismiss it there would close it.
  expect(within(dialog).getByRole('alert').textContent).toBe("Could not read or write Moonreel's data.");
  expect(screen.queryByText('Data not accessible')).toBeNull();
  expect(screen.getByRole('dialog')).toBe(dialog);
  expect([notes.value, save(dialog).getAttribute('aria-busy')]).toEqual(['The tide tables.', null]);

  // The old failure says nothing of what is asked now.
  await user.click(save(dialog));
  expect(within(dialog).queryByRole('alert')).toBeNull();
});

it('says by a toast that a save failed when the dialog was left meanwhile', async () => {
  let fail = () => {};
  open(undefined, {
    library_set_entry: () =>
      new Promise((_, reject) => {
        fail = () => reject({ code: 'storage.io', retryable: true });
      }),
  });
  const user = userEvent.setup();
  const dialog = await scoring(user, 'Salt Road');
  await user.type(within(dialog).getByRole('textbox', { name: 'Notes' }), 'x');
  await user.click(save(dialog));
  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

  await act(async () => fail());

  expect(await screen.findAllByText('Data not accessible')).not.toEqual([]);
});

it('can be left while a save is under way, which then leaves the next opening alone', async () => {
  let finish = () => {};
  open(undefined, {
    library_set_entry: () =>
      new Promise<null>((resolve) => {
        finish = () => resolve(null);
      }),
  });
  const user = userEvent.setup();
  const first = await scoring(user, 'Salt Road');
  await user.type(within(first).getByRole('textbox', { name: 'Notes' }), 'x');
  await user.click(save(first));

  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  const second = await scoring(user, 'Salt Road');
  await act(async () => finish());

  expect(screen.getByRole('dialog')).toBe(second);
});

it('says of an empty list that nothing is there, and leads to the search', async () => {
  open('empty');
  const user = userEvent.setup();

  await screen.findByText('Nothing here yet');
  expect(tab(/^Watching/).textContent).toBe('Watching 0');
  await expectAccessible();
  await user.click(screen.getByRole('button', { name: 'Search' }));
  expect(await screen.findByRole('dialog', { name: 'Search' })).toBeTruthy();
});

it('gives the heading the focus when the last show of a list leaves it', async () => {
  open();
  const user = userEvent.setup();
  await list();
  await user.click(tab(/^Paused/));
  (await card('Glass Orchard', 'Paused')).focus();

  await user.keyboard('{Shift>}{F10}{/Shift}');
  await user.click(await screen.findByRole('menuitemradio', { name: 'Dropped' }));

  await screen.findByText('Nothing here yet');
  await waitFor(() => expect(document.activeElement).toBe(screen.getByRole('heading', { level: 1 })));
});

it('draws skeletons, and after a while says what is waited for', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  open('slow');

  await screen.findByRole('heading', { level: 1 });
  await act(() => vi.advanceTimersByTimeAsync(8_000));

  expect(screen.getByText('Loading…')).toBeTruthy();
  expect(screen.queryByRole('list', { name: 'Watching' })).toBeNull();
});

it('offers to read a list again that could not be read', async () => {
  const read = unreadable();
  const { library_list } = (await import('../../api/mocks/library')).libraryMock(() => {
    throw new Error('Not asked for.');
  });
  let args: Parameters<typeof library_list>[0];
  open(undefined, {
    library_list: (asked) => {
      args = asked;
      return read.answer();
    },
  });
  const user = userEvent.setup();

  await screen.findByRole('alert');
  await expectAccessible();
  await pressAndFail(user, read);

  read.recover(() => library_list(args));
  await user.click(screen.getByRole('button', { name: 'Retry' }));

  expect(await items()).toHaveLength(3);
});

it('follows a change made elsewhere', async () => {
  open();
  await list();

  await act(async () => {
    await commands.library_set_entry(32, { status: 'completed' });
    // As the host says it, for whatever made the change.
    await emit('moonreel://library/changed', { anilist_id: 32 });
  });

  await waitFor(async () => expect(await items()).toHaveLength(2));
  expect(tab(/^Completed/).textContent).toBe('Completed 3');
});

it('makes a collection, and deletes it again without its shows', async () => {
  open();
  const user = userEvent.setup();
  await list();

  await user.click(screen.getByRole('button', { name: 'New collection' }));
  const dialog = await screen.findByRole('dialog', { name: 'New collection' });
  await expectAccessible(dialog);
  await user.type(within(dialog).getByRole('textbox', { name: 'Name' }), ' Winter {Enter}');

  await waitFor(() => expect(tab(/^Winter 0$/).getAttribute('aria-selected')).toBe('true'));
  expect(await screen.findByText(/^No show is in this collection/)).toBeTruthy();

  await user.click(tab(/^Rainy days/));
  await user.click(await screen.findByRole('button', { name: 'Delete collection' }));
  const asked = await screen.findByRole('dialog', { name: 'Delete the collection Rainy days?' });
  expect(asked.textContent).toContain('The shows in it stay on your lists.');
  await user.click(within(asked).getByRole('button', { name: 'Delete collection' }));

  await waitFor(() => expect(screen.queryByRole('tab', { name: /^Rainy days/ })).toBeNull());
  expect(tab(/^Watching 3$/).getAttribute('aria-selected')).toBe('true');
});

it('says that a collection which goes is deleted on AniList too', async () => {
  open(undefined, { library_collections: () => [{ name: 'Winter', shows: 0, on_anilist: true }] });
  const user = userEvent.setup();
  await list();

  await user.click(tab(/^Winter/));
  await user.click(await screen.findByRole('button', { name: 'Delete collection' }));

  expect((await screen.findByRole('dialog')).textContent).toContain('on AniList is deleted too');
});
