// SPDX-License-Identifier: GPL-3.0-or-later
// How the players are called.
import i18next from 'i18next';
import type { Backend } from '../../api/bindings/Backend';

// Named in full, so that the check of the translation files finds them.
export const PLAYERS = {
  embedded: 'common:backend.embedded',
  mpv: 'common:backend.mpv',
  iina: 'common:backend.iina',
  vlc: 'common:backend.vlc',
  syncplay: 'common:backend.syncplay',
  custom: 'common:backend.custom',
  // A sitting of an import that did not say what played it.
  unknown: 'common:backend.unknown',
} as const satisfies Record<Backend | 'unknown', string>;

/** `custom` is the user's own name for the custom command. */
export function playerName(backend: Backend, custom?: string): string {
  return (backend === 'custom' && custom) || i18next.t(PLAYERS[backend]);
}

/** The host names players by their IDs, as the parameters `backend`, `used` and `tool` of its codes. */
export function namedPlayers<T extends Record<string, unknown>>(params: T, custom?: string): T {
  const named: Record<string, unknown> = { ...params };
  for (const key of ['backend', 'used', 'tool']) {
    const id = named[key];
    if (typeof id === 'string' && Object.hasOwn(PLAYERS, id)) named[key] = playerName(id as Backend, custom);
  }
  return named as T;
}
