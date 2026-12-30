// SPDX-License-Identifier: GPL-3.0-or-later
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';
import { commands } from '.';
import type { SourceShow } from '../bindings/SourceShow';
import type { WantedShow } from '../bindings/WantedShow';
import { COMMAND_NAMES } from '../commands.generated';
import { installMocks } from '../mocks';
import { searchFixture } from '../mocks/catalog';

afterEach(clearMocks);

describe('the catalog commands', () => {
  const local: WantedShow = { local: 7 };
  const [named, unnamed] = searchFixture as [SourceShow, SourceShow];
  const calls = {
    catalog_show: () => commands.catalog_show(local),
    catalog_home: () => commands.catalog_home(true),
    catalog_search_own: () => commands.catalog_search_own('a show'),
    catalog_search: () => commands.catalog_search('a show'),
    catalog_search_metadata: () => commands.catalog_search_metadata('a show'),
    catalog_check_connection: () => commands.catalog_check_connection(),
    catalog_rematch: () => commands.catalog_rematch(local, { anilist: 3 }),
    catalog_discover: () => commands.catalog_discover({ genres: ['Drama'], page: 2 }),
    catalog_episode_metadata: () => commands.catalog_episode_metadata(1),
    catalog_rows: () => commands.catalog_rows(['trending', 'because:1'], { refresh: true, background: true }),
    catalog_taste: () => commands.catalog_taste(),
    catalog_schedule: () => commands.catalog_schedule(1, 2),
    catalog_filters: () => commands.catalog_filters(),
    catalog_studio: () => commands.catalog_studio(3, 2, 'newest'),
    catalog_staff: () => commands.catalog_staff(12),
    catalog_character: () => commands.catalog_character(11, 1),
    catalog_cast: () => commands.catalog_cast(1),
    catalog_open_link: () => commands.catalog_open_link(1, 'https://example.org/lantern'),
  };

  it('all have a fixture', async () => {
    installMocks();
    expect(Object.keys(calls)).toEqual(
      expect.arrayContaining(COMMAND_NAMES.filter((name) => name.startsWith('catalog_'))),
    );

    // Some answer with nothing but that they are done.
    for (const call of Object.values(calls)) await expect(call()).resolves.toBeDefined();
  });

  it('go on with the source result that was chosen for a show without an ID', async () => {
    installMocks();
    const known: WantedShow = { anilist: 3 };

    await expect(commands.catalog_rematch(local, { source: named })).resolves.toEqual({ anilist: named.anilist_id });
    await expect(commands.catalog_rematch({ local: 8 }, { source: unnamed })).resolves.toEqual({ local: 7 });
    await expect(commands.catalog_rematch(known, { source: named })).resolves.toEqual(known);
  });

  it('send their arguments under the names the host expects', async () => {
    const sent: unknown[] = [];
    mockIPC((command, args) => {
      sent.push([command, args]);
      return null;
    });

    for (const call of Object.values(calls)) await call();

    expect(sent).toEqual([
      ['catalog_show', { show: local }],
      ['catalog_home', { refresh: true }],
      ['catalog_search_own', { text: 'a show' }],
      ['catalog_search', { text: 'a show' }],
      ['catalog_search_metadata', { title: 'a show' }],
      ['catalog_check_connection', {}],
      ['catalog_rematch', { show: local, to: { anilist: 3 } }],
      ['catalog_discover', { filter: { genres: ['Drama'], page: 2 } }],
      ['catalog_episode_metadata', { anilistId: 1 }],
      ['catalog_rows', { ids: ['trending', 'because:1'], refresh: true, background: true }],
      ['catalog_taste', {}],
      ['catalog_schedule', { from: 1, to: 2 }],
      ['catalog_filters', {}],
      ['catalog_studio', { id: 3, page: 2, sort: 'newest' }],
      ['catalog_staff', { id: 12 }],
      ['catalog_character', { id: 11, page: 1 }],
      ['catalog_cast', { anilistId: 1 }],
      ['catalog_open_link', { anilistId: 1, url: 'https://example.org/lantern' }],
    ]);
  });
});
