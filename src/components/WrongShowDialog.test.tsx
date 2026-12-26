// SPDX-License-Identifier: GPL-3.0-or-later
// The dialog as it is met: on a show's page, over the whole app.
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks, type Answers } from '../api/mocks';
import { rematchFixture } from '../api/mocks/catalog';
import { scenario, type ScenarioName } from '../api/mocks/scenarios';
import type { Rematch } from '../api/bindings/Rematch';
import type { WantedShow } from '../api/bindings/WantedShow';
import { openApp } from '../test/app';
import { expectAccessible } from '../test/axe';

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

  expect(await within(inside).findByText(/move to “The Lantern Keeper: Second Watch”/)).toBeTruthy();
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

  expect((await within(inside).findByRole('alert')).textContent).toBe("Could not read or write Moonreel's data.");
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
