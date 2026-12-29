// SPDX-License-Identifier: GPL-3.0-or-later
// The host's events, typed (docs/03-architecture.md, Events). Nothing else listens to them.
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { AppUpdate } from './bindings/AppUpdate';
import type { AuthCallback } from './bindings/AuthCallback';
import type { ConnectionState } from './bindings/ConnectionState';
import type { GamepadEvent } from './bindings/GamepadEvent';
import type { LibraryChanged } from './bindings/LibraryChanged';
import type { NextOffer } from './bindings/NextOffer';
import type { PlayerSnapshot } from './bindings/PlayerSnapshot';
import type { ProjectMessage } from './bindings/ProjectMessage';
import type { ScanProgress } from './bindings/ScanProgress';
import type { SetupProgress } from './bindings/SetupProgress';
import type { SkipSegment } from './bindings/SkipSegment';
import type { Toast } from './bindings/Toast';
import type { EventName } from './events.generated';

interface Payloads {
  'moonreel://app/close-requested': null;
  'moonreel://app/connection': ConnectionState;
  'moonreel://auth/callback': AuthCallback;
  'moonreel://input/gamepad': GamepadEvent;
  'moonreel://library/changed': LibraryChanged;
  'moonreel://library/scan-progress': ScanProgress;
  'moonreel://notify/toast': Toast;
  'moonreel://player/next-offer': NextOffer;
  'moonreel://player/skip-offer': SkipSegment;
  'moonreel://player/state': PlayerSnapshot;
  'moonreel://setup/progress': SetupProgress;
  'moonreel://updates/app': AppUpdate;
  'moonreel://updates/messages': ProjectMessage[];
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
