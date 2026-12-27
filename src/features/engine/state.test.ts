// SPDX-License-Identifier: GPL-3.0-or-later
import { expect, it } from 'vitest';
import type { EnginePack } from '../../api/bindings/EnginePack';
import type { EnginePacks } from '../../api/bindings/EnginePacks';
import type { EngineStatus } from '../../api/bindings/EngineStatus';
import { enginePacksFixture, engineStatusFixture, newerPackFixture, untestedPackFixture } from '../../api/mocks/engine';
import { advice, newerPack, standing } from './state';

const ACTIVE = enginePacksFixture.packs.find((pack) => pack.active)!;
const packs = (list: EnginePack[], more: Partial<EnginePacks> = {}): EnginePacks => ({
  ...enginePacksFixture,
  ...more,
  packs: list,
});
const PINNED = { ...ACTIVE, pinned: true };
const UNTESTED = { ...untestedPackFixture, active: true };
const NOW = 1_766_900_000;
const HOUR = 60 * 60;
const FAILED = { ...untestedPackFixture, test: 'failed', tested_at: NOW - HOUR } as const;
const NEWER = { pack: newerPackFixture.id, version: newerPackFixture.ani_cli_version };
const NEEDS_APP = { needs_app: { pack: '9.0.0-fixture-1', version: '9.0.0' } };
const CHECK_ERROR = { check_error: { code: 'updates.manifest_unreachable', retryable: true } } as Partial<EnginePacks>;

it.each<[string, Partial<EngineStatus>, Partial<EnginePacks>]>([
  ['missing', { pack: null, origin: 'untested' }, { works: false }],
  ['untested', { origin: 'untested', mode: 'fallback' }, { works: false }],
  ['broken', { mode: 'fallback' }, { works: false }],
  ['limited', { mode: 'fallback', last_use: null }, {}],
  ['unused', { last_use: null }, {}],
  ['working', {}, {}],
])('calls an engine %s before all that comes after it', (word, status, more) => {
  expect(standing({ ...engineStatusFixture, ...status }, { ...enginePacksFixture, ...more })).toBe(word);
});

it.each<[string, EnginePacks]>([
  // An untested engine is left first, whatever else there is.
  ['leave_untested', packs([UNTESTED, newerPackFixture], { ...NEEDS_APP, available: NEWER })],
  ['unpin', packs([newerPackFixture, PINNED], { available: NEWER })],
  ['update', packs([newerPackFixture, ACTIVE], { ...NEEDS_APP, available: NEWER })],
  ['needs_app', packs([ACTIVE], { ...NEEDS_APP, ...CHECK_ERROR })],
  ['check_failed', packs([ACTIVE], { ...CHECK_ERROR, checked_recently: false })],
  ['check', packs([ACTIVE], { checked_recently: false })],
  ['nothing_works', packs([ACTIVE, FAILED])],
  ['try_newest', packs([ACTIVE])],
  // One of long ago, or from before the engine in use, says nothing about the newest now.
  ['try_newest', packs([ACTIVE, { ...FAILED, tested_at: NOW - 24 * HOUR }])],
  ['try_newest', packs([{ ...ACTIVE, activated_at: NOW - HOUR + 1 }, FAILED])],
  // A test without an answer says nothing about it.
  ['try_newest', packs([ACTIVE, { ...FAILED, test: 'unclear' }])],
  // Without a key no list is asked for.
  ['try_newest', packs([ACTIVE], { can_check: false, checked_recently: false })],
])('advises %s', (kind, state) => {
  expect(advice(state, NOW).kind).toBe(kind);
});

it('leaves it to the host which pack is newer', () => {
  const older = { ...newerPackFixture, released_at: ACTIVE.released_at! - 1 };

  expect(newerPack(packs([newerPackFixture, ACTIVE]))).toBeUndefined();
  expect(newerPack(packs([older, ACTIVE], { available: NEWER }))).toBe(older);
});
