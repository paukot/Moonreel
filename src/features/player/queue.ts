// SPDX-License-Identifier: GPL-3.0-or-later
// What waits to be played. The host keeps it with the session (docs/05, The queue).
import type { PlayerSnapshot } from '../../api/bindings/PlayerSnapshot';
import { usePlayerStore } from './store';

/** The host takes no more, and says so. */
export const MOST_QUEUED = 100;

/** There has to be a session, with a player that says when a file has ended. */
const takesMore = (snapshot: PlayerSnapshot | null) =>
  snapshot !== null &&
  (snapshot.capabilities.control ||
    snapshot.state === 'resolving' ||
    snapshot.state === 'loading' ||
    (snapshot.state === 'ended' && !snapshot.asks_if_watched));

export const useTakesQueue = () => usePlayerStore((state) => takesMore(state.snapshot));

/** `list` in an order of chance, each as likely as the others. */
export function shuffled<T>(list: readonly T[]): T[] {
  const order = [...list];
  for (let last = order.length - 1; last > 0; last--) {
    const other = Math.floor(Math.random() * (last + 1));
    [order[last], order[other]] = [order[other]!, order[last]!];
  }
  return order;
}
