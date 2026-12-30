// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import type { ShowCard } from '../../api/bindings/ShowCard';
import { installMocks, type Answers } from '../../api/mocks';
import { catalogFixture } from '../../api/mocks/catalog';
import { rowFixture, showCardFixture } from '../../api/mocks/rows';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';
import { pressAndFail, unreadable } from '../../test/retry';

afterEach(() => clearMocks());

/** The quick view of `card`, opened from the top of Home. */
async function open(card: ShowCard, more: Answers = {}) {
  installMocks({
    catalog_rows: ({ ids }) =>
      (ids as string[]).map((id) => ({ ...rowFixture('season'), id, shows: id === 'season' ? [card] : [] })),
    ...more,
  });
  const router = openApp('/');
  const user = userEvent.setup();
  await user.click(await screen.findByRole('button', { name: 'More info' }));
  return { router, user, view: await screen.findByRole('dialog') };
}

const button = (view: HTMLElement, name: string | RegExp) => within(view).getByRole('button', { name });

it('has the first episodes on disk, and goes on where the show was left', async () => {
  const play = vi.fn(() => 1);
  const { user, view } = await open(showCardFixture(1), { player_play: play });

  expect((await within(view).findByRole('heading', { name: /^On disk/ })).textContent).toContain('4 episodes');
  expect(within(view).queryByRole('button', { name: /^Episode 4/ })).toBeNull();
  await expectAccessible();

  // The card did not know that episode 1 is watched.
  await user.click(await within(view).findByRole('button', { name: 'Resume episode 2' }));
  await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  expect(play).toHaveBeenCalledWith({
    request: expect.objectContaining({ show: { anilist: 1 }, episode: '2', start: 'resume' }),
  });
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
});

it('leads to the page of a show that is not on disk', async () => {
  const { router, user, view } = await open(showCardFixture(21));

  expect(within(view).queryByText('On disk')).toBeNull();
  expect(within(view).queryByRole('button', { name: /^(Play|Resume)/ })).toBeNull();
  await user.click(button(view, 'Open page'));
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/21'));
});

it('says why nothing is known of a show, and keeps Retry while it is asked again', async () => {
  const read = unreadable();
  const { user, view } = await open(
    { ...showCardFixture(21), show: { anilist_id: 21, title: 'Tide Tables', info: null } },
    {
      catalog_show: ({ show, refresh }) =>
        refresh ? read.answer() : { ...catalogFixture(show as { anilist: number }), info: null, stale: true },
    },
  );

  await within(view).findByRole('alert');
  await pressAndFail(user, read);
  expect(button(view, 'Open page')).toBeTruthy();
});
