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
  const guess = { anilist_id: 3, confidence: 0.95, tentative: false };
  const calls = {
    catalog_show: () => commands.catalog_show(local),
    catalog_home: () => commands.catalog_home('local'),
    catalog_match_results: () => commands.catalog_match_results(searchFixture),
    catalog_open_result: () => commands.catalog_open_result(unnamed, guess),
    catalog_identify: () => commands.catalog_identify(7),
    catalog_search_metadata: () => commands.catalog_search_metadata('a show'),
    catalog_check_connection: () => commands.catalog_check_connection(),
    catalog_rematch: () => commands.catalog_rematch(local, { anilist: 3 }),
    catalog_discover: () =>
      commands.catalog_discover({
        search: null,
        genre: null,
        season: null,
        year: null,
        format: null,
        status: null,
        sort: null,
        page: null,
      }),
    catalog_episode_metadata: () => commands.catalog_episode_metadata(1),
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
      ['catalog_home', { part: 'local' }],
      ['catalog_match_results', { results: searchFixture }],
      ['catalog_open_result', { result: unnamed, guess }],
      ['catalog_identify', { localId: 7 }],
      ['catalog_search_metadata', { title: 'a show' }],
      ['catalog_check_connection', {}],
      ['catalog_rematch', { show: local, to: { anilist: 3 } }],
      [
        'catalog_discover',
        {
          filter: {
            search: null,
            genre: null,
            season: null,
            year: null,
            format: null,
            status: null,
            sort: null,
            page: null,
          },
        },
      ],
      ['catalog_episode_metadata', { anilistId: 1 }],
    ]);
  });
});
