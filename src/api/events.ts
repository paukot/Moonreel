// SPDX-License-Identifier: GPL-3.0-or-later
// The host's events, typed (docs/03-architecture.md, Events). Nothing else listens to them.
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { Toast } from './bindings/Toast';
import type { EventName } from './events.generated';

interface Payloads {
  'moonreel://notify/toast': Toast;
}

// Fails the type check when an event of the host has no payload here, or the other way round.
type Complete<T extends Record<EventName, unknown> & Record<Exclude<keyof T, EventName>, never>> = T;
export type EventPayloads = Complete<Payloads>;

/** Resolves with the function that stops listening. */
export function onHostEvent<E extends EventName>(
  event: E,
  handler: (payload: EventPayloads[E]) => void,
): Promise<UnlistenFn> {
  return listen<EventPayloads[E]>(event, ({ payload }) => handler(payload));
}
