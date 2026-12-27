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
const FAILED = { ...untestedPackFixture, test: 'failed' } as const;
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
  ['leave_untested', packs([UNTESTED, newerPackFixture], NEEDS_APP)],
  ['unpin', packs([newerPackFixture, PINNED])],
  ['update', packs([newerPackFixture, ACTIVE], NEEDS_APP)],
  ['needs_app', packs([ACTIVE], { ...NEEDS_APP, ...CHECK_ERROR })],
  ['check_failed', packs([ACTIVE], { ...CHECK_ERROR, checked_recently: false })],
  ['check', packs([ACTIVE], { checked_recently: false })],
  ['nothing_works', packs([ACTIVE, FAILED])],
  ['try_newest', packs([ACTIVE])],
  // A test without an answer says nothing about it.
  ['try_newest', packs([ACTIVE, { ...FAILED, test: 'unclear' }])],
  // Without a key no list is asked for.
  ['try_newest', packs([ACTIVE], { can_check: false, checked_recently: false })],
])('advises %s', (kind, state) => {
  expect(advice(state).kind).toBe(kind);
});

it('takes only a checked pack that came out later for a newer one', () => {
  const at = ACTIVE.released_at!;
  const older = { ...newerPackFixture, id: 'older', released_at: at - 1 };
  const withdrawn = { ...newerPackFixture, id: 'withdrawn', state: 'revoked' } as const;
  const newest = { ...newerPackFixture, id: 'newest', released_at: newerPackFixture.released_at! + 1 };

  expect(newerPack(packs([older, withdrawn, FAILED, ACTIVE]))).toBeUndefined();
  expect(newerPack(packs([newerPackFixture, newest, ACTIVE]))?.id).toBe('newest');
  expect(newerPack(packs([newerPackFixture, UNTESTED]))).toBeUndefined();
});
