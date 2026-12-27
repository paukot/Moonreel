// SPDX-License-Identifier: GPL-3.0-or-later
// The dialog as it is met: on a show's page, over the whole app.
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { emit } from '@tauri-apps/api/event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../api/mocks';
import { catalogFixture, metadataFixture, rematchFixture } from '../api/mocks/catalog';
import { episodesFixture, searchFixture } from '../api/mocks/engine';
import { playingFixture } from '../api/mocks/player';
import { scenario, type ScenarioName } from '../api/mocks/scenarios';
import type { Rematch } from '../api/bindings/Rematch';
import { usePlayerStore } from '../features/player/store';
import type { WantedShow } from '../api/bindings/WantedShow';
import { openApp } from '../test/app';
import { expectAccessible } from '../test/axe';
import { pressAndFail, unreadable } from '../test/retry';

afterEach(() => clearMocks());

type User = ReturnType<typeof userEvent.setup>;

function open(path: string, more: Answers = {}, name?: ScenarioName) {
  const rematch = vi.fn(({ show, to }: Record<string, unknown>) => rematchFixture(show as WantedShow, to as Rematch));
  installMocks({ catalog_rematch: rematch, ...scenario(name ? [name] : []).answers, ...more });
  return { router: openApp(path), rematch, user: userEvent.setup() };
}

const dialog = () => screen.findByRole('dialog', { name: 'Is this the right show?' });
const more = () => screen.findByRole('button', { name: 'More' });

async function fromTheMenu(user: User) {
  await user.click(await more());
  await user.click(await screen.findByRole('menuitem', { name: 'Wrong show?' }));
  return dialog();
}

async function look(user: User, inside: HTMLElement, field: string, query: string) {
  const input = within(inside).getByRole('textbox', { name: field });
  await user.clear(input);
  await user.type(input, `${query}{Enter}`);
}

/** The dialog with the second entry chosen on AniList. */
async function chooseSecond(user: User) {
  const inside = await fromTheMenu(user);
  await look(user, inside, 'Title on AniList', 'keeper');
  await user.click(await within(inside).findByRole('radio', { name: /Second Watch/ }));
  return inside;
}

const save = (inside: HTMLElement) => within(inside).getByRole('button', { name: 'Save' });

it('says what the source calls the show and what it was matched to, and gives the focus back', async () => {
  const { user } = open('/show/1');
  const inside = await fromTheMenu(user);

  expect(within(inside).getByText('The source calls it').nextSibling?.textContent).toBe('The Lantern Keeper');
  expect(within(inside).getByText('Moonreel matched it to').nextSibling?.textContent).toContain('The Lantern Keeper');
  expect(within(inside).getByRole('button', { name: 'Save' }).hasAttribute('disabled')).toBe(true);
  await expectAccessible(inside);

  await user.keyboard('{Escape}');
  await waitFor(async () => expect(document.activeElement).toBe(await more()));
});

it.each([
  ['Title on AniList', 'catalog_search_metadata', () => metadataFixture, /Second Watch/],
  ['Title at the source', 'engine_search', () => searchFixture, /Paper Harbour/],
] as const)('keeps Retry while "%s" is searched again, and then goes on', async (field, command, found, one) => {
  const read = unreadable();
  const { user } = open('/show/1', { [command]: read.answer });
  const inside = await fromTheMenu(user);
  if (command === 'engine_search') {
    await user.click(within(inside).getByRole('radio', { name: 'Pick a different source result' }));
  }
  await look(user, inside, field, 'keeper');

  await pressAndFail(user, read);
  read.recover(found);
  await user.click(within(inside).getByRole('button', { name: 'Retry' }));

  // The button goes with the message, and the focus back to what was searched.
  expect(await within(inside).findByRole('radio', { name: one })).toBeTruthy();
  await waitFor(() => expect(document.activeElement).toBe(within(inside).getByRole('textbox', { name: field })));
});

it('searches AniList when asked to, and records no search', async () => {
  const search = vi.fn(() => []);
  const record = vi.fn(() => null);
  const { user } = open('/show/1', { catalog_search_metadata: search, history_record_search: record });
  const inside = await fromTheMenu(user);

  const field = within(inside).getByRole('textbox', { name: 'Title on AniList' });
  await user.clear(field);
  await user.type(field, 'keeper');
  expect(search).not.toHaveBeenCalled();
  await user.keyboard('{Enter}');

  expect(await within(inside).findByText('Nothing found for “keeper”.')).toBeTruthy();
  expect(search).toHaveBeenCalledTimes(1);
  expect(record).not.toHaveBeenCalled();
});

it('asks before what was watched moves to another entry, and then moves to its page', async () => {
  const { router, rematch, user } = open('/show/1');
  const inside = await fromTheMenu(user);
  await look(user, inside, 'Title on AniList', 'keeper');
  await user.click(await within(inside).findByRole('radio', { name: /Second Watch/ }));
  await user.click(within(inside).getByRole('button', { name: 'Save' }));

  const question = await within(inside).findByText(/came with this match move to/);
  expect(question.textContent).toContain('move to “The Lantern Keeper: Second Watch”');
  await waitFor(() => expect(document.activeElement?.textContent).toBe('Back'));
  expect(rematch).not.toHaveBeenCalled();
  await expectAccessible(inside);
  await user.click(within(inside).getByRole('button', { name: 'Move and save' }));

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/2'));
  expect(rematch.mock.calls[0][0]).toEqual({ show: { anilist: 1 }, to: { anilist: 2 } });
  await waitFor(() =>
    expect(document.activeElement).toBe(
      screen.getByRole('heading', { level: 1, name: 'The Lantern Keeper: Second Watch' }),
    ),
  );
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('takes another source result without a question, and stays on the page', async () => {
  const { router, rematch, user } = open('/show/1');
  const inside = await fromTheMenu(user);
  await user.click(within(inside).getByRole('radio', { name: 'Pick a different source result' }));
  await look(user, inside, 'Title at the source', 'harbour');
  await user.click(await within(inside).findByRole('radio', { name: /Paper Harbour/ }));
  await user.click(within(inside).getByRole('button', { name: 'Save' }));

  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(rematch.mock.calls[0][0]).toEqual({
    show: { anilist: 1 },
    to: { source: expect.objectContaining({ title: 'Paper Harbour', local_id: 7 }) },
  });
  expect(router.state.location.pathname).toBe('/show/1');
});

it('opens from the check mark, and says in the dialog what did not save', async () => {
  const { user } = open('/show/4', {}, 'rematch-fails');
  const mark = await screen.findByRole('button', { name: 'Check match' });
  await user.click(mark);
  const inside = await dialog();
  await look(user, inside, 'Title on AniList', 'keeper');
  await user.click(await within(inside).findByRole('radio', { name: /Second Watch/ }));
  await user.click(within(inside).getByRole('button', { name: 'Save' }));

  const problem = await within(inside).findByRole('alert');
  expect(problem.textContent).toBe("Could not read or write Moonreel's data.");
  // Not in the part that scrolls, where a long list of results would hide it.
  const scrolls = document.getElementById(inside.getAttribute('aria-describedby')!)!;
  expect(scrolls.contains(problem)).toBe(false);
  await user.click(within(inside).getByRole('button', { name: 'Cancel' }));
  await waitFor(() => expect(document.activeElement).toBe(mark));
});

it('matches a show that has no entry yet, from its own button', async () => {
  const { router, user } = open('/show/local/9');
  await user.click(await screen.findByRole('button', { name: 'Match to AniList' }));
  const inside = await dialog();
  expect(within(inside).getByText('No AniList entry yet')).toBeTruthy();
  await look(user, inside, 'Title on AniList', 'keeper');
  await user.click(await within(inside).findByRole('radio', { name: /Second Watch/ }));
  await user.click(within(inside).getByRole('button', { name: 'Save' }));

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/2'));
  await waitFor(() => expect(document.activeElement?.tagName).toBe('H1'));
  expect(screen.queryByRole('button', { name: 'Match to AniList' })).toBeNull();
});

it('keeps the entry of a show that no address leads to', async () => {
  const { user } = open('/show/22');
  const inside = await fromTheMenu(user);

  const entry = within(inside).getByRole('radio', { name: 'Pick a different AniList entry' });
  expect(entry.getAttribute('aria-disabled') ?? entry.getAttribute('data-disabled')).not.toBeNull();
  expect(within(inside).getByRole('textbox', { name: 'Title at the source' })).toBeTruthy();
});

it('says that what was watched stays with the show when it would not go along', async () => {
  const stays = () => ({ ...catalogFixture({ anilist: 1 }), moves_along: false });
  const { rematch, user } = open('/show/1', { catalog_show: stays });
  const inside = await chooseSecond(user);
  await user.click(save(inside));

  expect(await within(inside).findByText(/list entry stay with this show/)).toBeTruthy();
  expect(within(inside).queryByRole('button', { name: 'Move and save' })).toBeNull();
  expect(rematch).not.toHaveBeenCalled();
  await user.click(save(inside));
  await waitFor(() => expect(rematch).toHaveBeenCalledTimes(1));
});

it('names the chosen show in its own language in the question', async () => {
  const japanese = { ...metadataFixture[1], title_english: null, title_romaji: null, title_native: '灯台守' };
  const { user } = open('/show/1', { catalog_search_metadata: () => [japanese] });
  const inside = await fromTheMenu(user);
  await look(user, inside, 'Title on AniList', 'keeper');
  await user.click(await within(inside).findByRole('radio', { name: /灯台守/ }));
  await user.click(save(inside));

  await within(inside).findByRole('button', { name: 'Back' });
  expect(within(inside).getByText('灯台守', { selector: 'p span' }).getAttribute('lang')).toBe('ja');
});

it('comes back from the question to the search and the choice as they were', async () => {
  const { user } = open('/show/1');
  const inside = await chooseSecond(user);
  await user.click(save(inside));
  await user.click(await within(inside).findByRole('button', { name: 'Back' }));

  expect((within(inside).getByRole('textbox', { name: 'Title on AniList' }) as HTMLInputElement).value).toBe('keeper');
  expect(
    within(inside)
      .getByRole('radio', { name: /Second Watch/ })
      .getAttribute('aria-checked'),
  ).toBe('true');
});

it('saves only an entry that is listed and marked', async () => {
  const search = ({ title }: Record<string, unknown>) => (title === 'keeper' ? metadataFixture : []);
  const { user } = open('/show/1', { catalog_search_metadata: search });
  const inside = await chooseSecond(user);
  expect(save(inside).hasAttribute('disabled')).toBe(false);

  await look(user, inside, 'Title on AniList', 'harbour');

  await within(inside).findByText('Nothing found for “harbour”.');
  expect(save(inside).hasAttribute('disabled')).toBe(true);
});

it('tells a screen reader that it searches and how many it found', async () => {
  let answer!: () => void;
  const search = () => new Promise((resolve) => (answer = () => resolve(metadataFixture)));
  const { user } = open('/show/1', { catalog_search_metadata: search });
  const inside = await fromTheMenu(user);
  await look(user, inside, 'Title on AniList', 'keeper');

  const said = () =>
    within(inside)
      .getAllByRole('status')
      .map((status) => status.textContent);
  await waitFor(() => expect(said()).toContain('Searching…'));
  await act(async () => answer());
  await waitFor(() => expect(said()).toContain('2 results'));
});

it('loads the new page when the session moved there before the re-match answered', async () => {
  let moved = false;
  let answer!: () => void;
  const rematch = () =>
    new Promise((resolve) => {
      answer = () => {
        moved = true;
        resolve({ anilist: 2 });
      };
    });
  // What the new page asks before the answer is never answered: its rows are still moving.
  const episodes = ({ show }: Record<string, unknown>) =>
    (show as { anilist: number }).anilist === 2 && !moved ? new Promise(() => {}) : episodesFixture;
  const { user } = open('/show/1', { catalog_rematch: rematch, engine_episodes: episodes });
  const wish = { show: { anilist: 1 }, title: 'The Lantern Keeper', episode: '2', mode: 'sub' as const };
  usePlayerStore.setState({ asked: { session: 1, wish } });
  const inside = await chooseSecond(user);
  await user.click(save(inside));
  await user.click(await within(inside).findByRole('button', { name: 'Move and save' }));

  await act(() => emit('moonreel://player/state', { ...playingFixture, session_id: 1, anilist_id: 2 }));
  await screen.findByRole('heading', { level: 1, name: 'The Lantern Keeper: Second Watch' });
  await act(async () => answer());

  expect(await screen.findByRole('list', { name: 'Episodes' })).toBeTruthy();
});

it('shows the list of the newly chosen result after a refresh that failed', async () => {
  let matched = false;
  const episodes = vi.fn(() =>
    matched ? episodesFixture : Promise.reject({ code: 'engine.result_shifted', retryable: false }),
  );
  const rematch = () => {
    matched = true;
    return { anilist: 1 };
  };
  const { user } = open('/show/1', { engine_episodes: episodes, catalog_rematch: rematch });
  await user.click(await screen.findByRole('button', { name: 'Refresh the episode list' }));
  await waitFor(() => expect(episodes).toHaveBeenCalledTimes(2));
  const inside = await fromTheMenu(user);
  await user.click(within(inside).getByRole('radio', { name: 'Pick a different source result' }));
  await look(user, inside, 'Title at the source', 'harbour');
  await user.click(await within(inside).findByRole('radio', { name: /Paper Harbour/ }));
  await user.click(save(inside));

  expect(await screen.findByRole('list', { name: 'Episodes' })).toBeTruthy();
});

it('moves what was watched along in the browser without a host', async () => {
  installMocks();
  const router = openApp('/show/1');
  const user = userEvent.setup();
  const inside = await chooseSecond(user);
  await user.click(save(inside));
  await user.click(await within(inside).findByRole('button', { name: 'Move and save' }));

  // The address changes before the page does: until then the list is the other show's.
  await screen.findByRole('heading', { level: 1, name: 'The Lantern Keeper: Second Watch' });
  expect(router.state.location.pathname).toBe('/show/2');
  const list = await screen.findByRole('list', { name: 'Episodes' });
  await waitFor(() => expect(within(list).getAllByRole('listitem')[0].textContent).toContain('Watched'));
});

/** The catalog answers for the first show, without an address the first `unaddressed` times. */
function learning(unaddressed: number) {
  const known = catalogFixture({ anilist: 1 });
  const read = vi.fn(() =>
    read.mock.calls.length > unaddressed ? known : { ...known, source_ref: null, source_title: null },
  );
  return read;
}

it('reads the show again once its episodes are listed, when no address was stored before', async () => {
  const read = learning(1);
  const { user } = open('/show/1', { catalog_show: read });
  await screen.findByRole('list', { name: 'Episodes' });
  await waitFor(() => expect(read).toHaveBeenCalledTimes(2));

  const inside = await fromTheMenu(user);
  expect(within(inside).getByText('The source calls it')).toBeTruthy();
  const entry = within(inside).getByRole('radio', { name: 'Pick a different AniList entry' });
  expect(entry.hasAttribute('disabled') || entry.getAttribute('aria-disabled') === 'true').toBe(false);
});

it('reads it only once more when there is still no address', async () => {
  const read = learning(Infinity);
  const { user } = open('/show/1', { catalog_show: read });
  await screen.findByRole('list', { name: 'Episodes' });
  await waitFor(() => expect(read).toHaveBeenCalledTimes(2));

  // A loop of reads would go on while the dialog is opened.
  await fromTheMenu(user);
  expect(read).toHaveBeenCalledTimes(2);
});
