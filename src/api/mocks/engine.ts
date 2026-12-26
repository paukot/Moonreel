// SPDX-License-Identifier: GPL-3.0-or-later
import type { EngineStatus } from '../bindings/EngineStatus';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { SelfTest } from '../bindings/SelfTest';
import type { SourceShow } from '../bindings/SourceShow';

/** An engine with a made-up pack that runs in bridge mode. */
export const engineStatusFixture: EngineStatus = {
  pack: '0.0.0-fixture-1',
  mode: 'bridge',
  mode_scope: 'links',
  shell: '/usr/bin/sh',
  curl: '/usr/bin/curl',
  user_agent: 'Fixture/1.0',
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
