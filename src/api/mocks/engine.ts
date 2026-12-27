// SPDX-License-Identifier: GPL-3.0-or-later
import type { EnginePacks } from '../bindings/EnginePacks';
import type { EngineStatus } from '../bindings/EngineStatus';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { SelfTest } from '../bindings/SelfTest';
import type { SourceShow } from '../bindings/SourceShow';

/** An engine with a made-up pack that runs in bridge mode. */
export const engineStatusFixture: EngineStatus = {
  pack: '0.0.0-fixture-1',
  ani_cli_version: '0.0.0',
  origin: 'bundled',
  mode: 'bridge',
  limited_by: null,
  problem: null,
  last_use: { at: 1_766_780_000, code: null },
  mode_scope: 'links',
  shell: '/usr/bin/sh',
  curl: '/usr/bin/curl',
  user_agent: 'Fixture/1.0',
};

/** The bundled pack in use, and an older one that was installed before it. */
export const enginePacksFixture: EnginePacks = {
  packs: [
    {
      id: '0.0.0-fixture-1',
      ani_cli_version: '0.0.0',
      origin: 'bundled',
      state: 'current',
      released_at: 1_766_700_000,
      installed: true,
      active: true,
      pinned: false,
      test: null,
      tested_at: null,
      removable: false,
    },
    {
      id: '0.0.0-fixture-0',
      ani_cli_version: '0.0.0',
      origin: 'signed',
      state: 'superseded',
      released_at: 1_764_100_000,
      installed: true,
      active: false,
      pinned: false,
      test: 'passed',
      tested_at: 1_764_200_000,
      removable: true,
    },
  ],
  checked_at: 1_766_780_000,
  checked_recently: true,
  check_error: null,
  list_date: 1_766_700_000,
  available: null,
  needs_app: null,
};

/** Shows with an AniList ID, and one that is only known by a local ID. */
export const searchFixture: SourceShow[] = [
  {
    source_ref: { provider: 'fixture', kind: { type: 'bridge', token: '1:a:1' } },
    title: 'The Lantern Keeper',
    anilist_id: 1,
    local_id: null,
    mal_id: 1,
  },
  {
    source_ref: { provider: 'fixture', kind: { type: 'fallback', query: 'lantern', index: 2, title: 'Paper Harbour' } },
    title: 'Paper Harbour',
    anilist_id: null,
    local_id: 7,
    mal_id: null,
  },
  {
    source_ref: { provider: 'fixture', kind: { type: 'bridge', token: '2:a:2' } },
    title: 'The Lantern Keeper: Second Watch',
    anilist_id: 2,
    local_id: null,
    mal_id: 2,
  },
];

export const episodesFixture: EpisodeNumber[] = ['1', '2', '2.5', '3'];

export const selfTestFixture: SelfTest = {
  mode: 'bridge',
  steps: [
    { operation: 'search', duration_ms: 420 },
    { operation: 'episodes', duration_ms: 310 },
    { operation: 'resolve', duration_ms: 1840 },
  ],
};
