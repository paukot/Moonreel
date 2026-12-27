// SPDX-License-Identifier: GPL-3.0-or-later
// What the engine's own words come to: how it does, and what the health banner offers. Pure, so
// that a page that is loaded again says the same as one that heard every change.
import type { EnginePack } from '../../api/bindings/EnginePack';
import type { EnginePacks } from '../../api/bindings/EnginePacks';
import type { EngineStatus } from '../../api/bindings/EngineStatus';

/** The pack that the host says is newer than the one in use. */
export const newerPack = ({ packs, available }: EnginePacks): EnginePack | undefined =>
  packs.find((pack) => pack.id === available?.pack);

/** The newest ani-cli that was tried and is not in use. */
export const triedPack = ({ packs }: EnginePacks) => packs.find((pack) => pack.origin === 'untested' && !pack.active);

export type Standing = 'missing' | 'untested' | 'broken' | 'limited' | 'unused' | 'working';

/** One word for the engine. The first that is true counts. */
export function standing(status: EngineStatus, packs: EnginePacks): Standing {
  if (!status.pack) return 'missing';
  if (status.origin === 'untested') return 'untested';
  if (!packs.works) return 'broken';
  if (status.mode === 'fallback') return 'limited';
  return status.last_use ? 'working' : 'unused';
}

/** What the health banner says and offers (docs/02, Engine page). */
export type Advice =
  | { kind: 'leave_untested'; pack: string }
  | { kind: 'unpin'; pack: string }
  | { kind: 'update'; pack: string }
  | { kind: 'needs_app' }
  | { kind: 'check' }
  | { kind: 'check_failed' }
  | { kind: 'nothing_works' }
  | { kind: 'try_newest' };

/** For an engine whose banner is due. */
export function advice(packs: EnginePacks): Advice {
  const active = packs.packs.find((pack) => pack.active);
  if (active?.origin === 'untested') return { kind: 'leave_untested', pack: active.id };
  const newer = newerPack(packs);
  if (newer) return { kind: active?.pinned ? 'unpin' : 'update', pack: newer.id };
  if (packs.needs_app) return { kind: 'needs_app' };
  // A build that trusts no list has nothing to ask for, and will never find anything.
  if (packs.can_check) {
    if (packs.check_error) return { kind: 'check_failed' };
    if (!packs.checked_recently) return { kind: 'check' };
  }
  return triedPack(packs)?.test === 'failed' ? { kind: 'nothing_works' } : { kind: 'try_newest' };
}
