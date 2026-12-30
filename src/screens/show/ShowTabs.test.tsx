// SPDX-License-Identifier: GPL-3.0-or-later
// The parts of the show page beside its episodes, and a folder that has no match yet.
import { clearMocks } from '@tauri-apps/api/mocks';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { catalogFixture } from '../../api/mocks/catalog';
import { scenario } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

const title = (name: string) => screen.findByRole('heading', { level: 1, name });
const tab = (name: string) => screen.getByRole('tab', { name });

const PARTS: [address: string, name: string, says: RegExp][] = [
  ['more', 'More like this', /Tide Tables/],
  ['details', 'Details', /3,120/],
  ['cast', 'Cast and staff', /Ada Lanternfield/],
  ['related', 'Related', /Harbour Lights/],
  ['reviews', 'Reviews', /31 of 34 found it helpful/],
];

it.each(PARTS)('opens the part that the address names: %s', async (address, name, says) => {
  installMocks();
  openApp(`/show/1?tab=${address}`);

  expect((await screen.findByRole('tab', { name })).getAttribute('aria-selected')).toBe('true');
  expect((await screen.findAllByText(says)).length).toBeGreaterThan(0);
  await expectAccessible();
});

it('keeps the part in the address, and Back leaves the page rather than going through them', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/history');
  await screen.findByRole('heading', { level: 1, name: 'History' });
  await act(() => router.navigate('/show/1'));
  await title('The Lantern Keeper');

  await user.click(tab('Details'));
  await user.click(tab('Reviews'));
  expect(router.state.location.search).toBe('?tab=reviews');

  await act(() => router.navigate(-1));
  expect(router.state.location.pathname).toBe('/history');
});

it('shows the episodes where the address names a part this show has not', async () => {
  installMocks();
  openApp('/show/21?tab=reviews');
  await title('Tide Tables');

  expect(tab('Episodes').getAttribute('aria-selected')).toBe('true');
  expect(screen.queryByRole('tab', { name: 'Reviews' })).toBeNull();
});

it('hides a tag that gives something away until asked', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/show/1?tab=details');
  await screen.findByRole('link', { name: /Lighthouse/ });
  expect(screen.queryByRole('link', { name: /Time Skip/ })).toBeNull();

  await user.click(screen.getByRole('button', { name: /spoiler/i }));

  expect(screen.getByRole('link', { name: /Time Skip/ }).textContent).toContain('Spoiler');
});

it('changes the voices with the language', async () => {
  installMocks();
  const user = userEvent.setup();
  openApp('/show/1?tab=cast');
  expect((await screen.findAllByText('Hana Mori')).length).toBe(2);

  await user.click(await screen.findByRole('combobox', { name: 'Voices in' }));
  await user.click(await screen.findByRole('option', { name: 'English' }));

  expect(await screen.findByText('Ada Field')).toBeTruthy();
  expect(screen.queryByText('Hana Mori')).toBeNull();
});

it('opens the trailer, a review and a link in the browser through the host', async () => {
  const open = vi.fn(() => null);
  const link = vi.fn(() => null);
  installMocks({ app_open_external: open, catalog_open_link: link });
  const user = userEvent.setup();
  openApp('/show/1');
  await title('The Lantern Keeper');

  await user.click(screen.getByRole('button', { name: 'Trailer' }));
  expect(open).toHaveBeenLastCalledWith({ url: 'https://www.youtube.com/watch?v=lantern-1' });

  await user.click(tab('Reviews'));
  await user.click(await screen.findByRole('button', { name: /A quiet show that trusts its viewers/ }));
  expect(open).toHaveBeenLastCalledWith({ url: 'https://anilist.co/review/21' });

  await user.click(tab('Details'));
  await user.click(await screen.findByRole('button', { name: /Official Site/ }));
  expect(link).toHaveBeenLastCalledWith({ anilistId: 1, url: 'https://example.org/lantern' });
});

it('has no trailer for a site it does not know', async () => {
  const known = catalogFixture({ anilist: 1 });
  installMocks({
    catalog_show: () => ({ ...known, info: { ...known.info!, trailer: { id: 'x', site: 'elsewhere' } } }),
  });
  openApp('/show/1');
  await title('The Lantern Keeper');

  expect(screen.queryByRole('button', { name: 'Trailer' })).toBeNull();
});

it.each(['details', 'cast', 'more', 'related', 'reviews'])(
  'stands the worst that AniList can say: %s',
  async (part) => {
    const said = vi.spyOn(console, 'error');
    installMocks(scenario(['worst']).answers);
    openApp(`/show/1?tab=${part}`);
    await screen.findByRole('tab', { selected: true });
    await waitFor(() => expect(screen.getByRole('tabpanel').textContent).not.toBe(''));

    expect(said).not.toHaveBeenCalled();
    said.mockRestore();
  },
);

it('plays from a folder without a match by the file, and leads to the match it is given', async () => {
  const play = vi.fn((_args: Record<string, unknown>) => 1);
  const match = vi.fn(() => null);
  installMocks({ player_play: play, local_group_match: match });
  const user = userEvent.setup();
  const router = openApp('/show/local/7');
  await title('Paper Harbour');
  const list = await screen.findByRole('list', { name: 'Episodes' });
  expect(within(list).getAllByRole('listitem')).toHaveLength(3);
  expect(screen.getAllByRole('tab')).toHaveLength(1);

  await user.click(within(list).getAllByRole('button')[0]);
  await waitFor(() => expect(play).toHaveBeenCalledOnce());
  expect((play.mock.calls[0][0] as { request: object }).request).toMatchObject({
    show: { local: 7 },
    episode: '1',
    file_id: 701,
  });

  await user.click(screen.getByRole('button', { name: 'Match to AniList' }));
  const dialog = await screen.findByRole('dialog', { name: 'Is this the right show?' });
  await user.click(within(dialog).getByRole('button', { name: 'Search' }));
  await user.click(await within(dialog).findByRole('radio', { name: /Second Watch/ }));
  await user.click(within(dialog).getByRole('button', { name: 'Save' }));
  await waitFor(() => expect(match).toHaveBeenCalledWith({ groupId: 7, anilistId: 2 }));
  await waitFor(() => expect(router.state.location.pathname).toBe('/show/2'));
});

it('leads from a folder that has been matched to its show', async () => {
  installMocks({ catalog_show: ({ show }) => ({ ...catalogFixture(show as { local: number }), anilist_id: 2 }) });
  const router = openApp('/show/local/7');

  await waitFor(() => expect(router.state.location.pathname).toBe('/show/2'));
});
