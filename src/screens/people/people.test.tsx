// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks } from '@tauri-apps/api/mocks';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { installMocks } from '../../api/mocks';
import { showCardFixture, staffFixture, studioFixture } from '../../api/mocks/rows';
import { scenario } from '../../api/mocks/scenarios';
import { openApp } from '../../test/app';
import { expectAccessible } from '../../test/axe';

afterEach(() => clearMocks());

const title = (name: string) => screen.findByRole('heading', { level: 1, name });
const grid = (name: string) => screen.findByRole('list', { name });

it('shows the works of a studio, in the order that is chosen', async () => {
  const ask = vi.fn(({ id }: Record<string, unknown>) => studioFixture(Number(id)));
  installMocks({ catalog_studio: ask });
  const user = userEvent.setup();
  const router = openApp('/studio/44');
  await title('Studio Breakwater');
  expect(screen.getByText('Animation studio')).toBeTruthy();
  expect(within(await grid('Shows')).getAllByRole('listitem')).toHaveLength(4);
  await expectAccessible();

  await user.click(screen.getByRole('radio', { name: 'Newest' }));
  await waitFor(() => expect(ask).toHaveBeenLastCalledWith({ id: 44, page: 1, sort: 'newest' }));
  expect(router.state.location.search).toBe('?sort=newest');

  await user.click(screen.getByRole('button', { name: 'Filter in Browse' }));
  expect(router.state.location.pathname).toBe('/browse');
  expect(router.state.location.search).toBe('?studio=44-Studio+Breakwater');
});

it('asks for the next page at the end of one, and says so when it fails', async () => {
  const page = studioFixture(44);
  let refuse = true;
  installMocks({
    catalog_studio: ({ page: number }) => {
      if (number === 1) return { ...page, studio: { ...page.studio, has_next_page: true } };
      return refuse
        ? Promise.reject({ code: 'catalog.offline', retryable: true })
        : { ...page, shows: [showCardFixture(35)] };
    },
  });
  const user = userEvent.setup();
  openApp('/studio/44');
  await title('Studio Breakwater');

  const alert = await screen.findByRole('alert');
  // What was there stays.
  expect(within(await grid('Shows')).getAllByRole('listitem')).toHaveLength(4);
  refuse = false;
  await user.click(within(alert).getByRole('button', { name: 'Retry' }));

  await waitFor(async () => expect(within(await grid('Shows')).getAllByRole('listitem')).toHaveLength(5));
});

it('says whom somebody speaks and what else they did, each show once', async () => {
  const known = staffFixture(12);
  installMocks({
    catalog_staff: () => ({
      ...known,
      staff: {
        ...known.staff,
        worked: ['Director', 'Script', 'Storyboard', 'Director'].map((role) => ({ anilist_id: 1, role })),
      },
    }),
  });
  const user = userEvent.setup();
  const router = openApp('/staff/12');
  await title('Hana Mori');
  expect(screen.getByText('森はな').getAttribute('lang')).toBe('ja');
  expect((await grid('Voice roles')).textContent).toContain('The Keeper');

  await user.click(screen.getByRole('tab', { name: 'Other work' }));
  const works = within(await grid('Other work')).getAllByRole('listitem');
  expect(works).toHaveLength(1);
  expect(works[0]!.textContent).toMatch(/Director.*Script.*and 1 more/);
  expect(router.state.location.search).toBe('?part=work');
  await expectAccessible();
});

it('leads from a show to a character, and from there to a voice', async () => {
  installMocks();
  const user = userEvent.setup();
  const router = openApp('/show/1?tab=cast');

  await user.click(await screen.findByRole('link', { name: /The Keeper/ }));
  await title('The Keeper');
  expect(router.state.location.pathname).toBe('/character/11');
  expect((await grid('Shows')).textContent).toContain('Main');
  await expectAccessible();

  await user.click(screen.getByRole('link', { name: /Ada Field.*English/ }));
  expect(router.state.location.pathname).toBe('/staff/13');
});

it('has nothing to try again for an address that AniList does not have', async () => {
  installMocks({ catalog_character: () => Promise.reject({ code: 'catalog.not_found', retryable: false }) });
  openApp('/character/99');

  const alert = await screen.findByRole('alert');
  expect(within(alert).queryByRole('button', { name: 'Retry' })).toBeNull();
  await expectAccessible();
});

it.each(['/studio/44', '/staff/12', '/character/11'])('stands the worst that AniList can say at %s', async (path) => {
  const said = vi.spyOn(console, 'error');
  installMocks(scenario(['worst']).answers);
  openApp(path);
  await waitFor(() => expect(screen.getAllByRole('list').length).toBeGreaterThan(0));

  expect(said).not.toHaveBeenCalled();
  said.mockRestore();
});
