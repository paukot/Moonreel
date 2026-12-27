// SPDX-License-Identifier: GPL-3.0-or-later
// The host's events, typed (docs/03-architecture.md, Events). Nothing else listens to them.
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { AppUpdate } from './bindings/AppUpdate';
import type { CloseRequest } from './bindings/CloseRequest';
import type { ConnectionState } from './bindings/ConnectionState';
import type { Destination } from './bindings/Destination';
import type { DownloadChanged } from './bindings/DownloadChanged';
import type { EngineStatus } from './bindings/EngineStatus';
import type { HealthBanner } from './bindings/HealthBanner';
import type { LibraryChanged } from './bindings/LibraryChanged';
import type { NextOffer } from './bindings/NextOffer';
import type { PlayerSnapshot } from './bindings/PlayerSnapshot';
import type { ProjectMessage } from './bindings/ProjectMessage';
import type { QueueSummary } from './bindings/QueueSummary';
import type { SetupProgress } from './bindings/SetupProgress';
import type { SkipSegment } from './bindings/SkipSegment';
import type { Toast } from './bindings/Toast';
import type { UpdateAvailable } from './bindings/UpdateAvailable';
import type { EventName } from './events.generated';

interface Payloads {
  'moonreel://app/close-requested': CloseRequest;
  'moonreel://app/connection': ConnectionState;
  'moonreel://app/navigate': Destination;
  'moonreel://downloads/changed': DownloadChanged;
  'moonreel://downloads/queue': QueueSummary;
  'moonreel://engine/health-banner': HealthBanner | null;
  /** Nothing: `engine_packs` would answer something else now. */
  'moonreel://engine/packs': null;
  'moonreel://engine/status': EngineStatus;
  'moonreel://library/changed': LibraryChanged;
  'moonreel://notify/toast': Toast;
  'moonreel://player/next-offer': NextOffer;
  'moonreel://player/skip-offer': SkipSegment;
  'moonreel://player/state': PlayerSnapshot;
  'moonreel://setup/progress': SetupProgress;
  'moonreel://updates/app': AppUpdate;
  'moonreel://updates/available': UpdateAvailable;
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
