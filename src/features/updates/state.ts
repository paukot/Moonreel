// SPDX-License-Identifier: GPL-3.0-or-later
// What there is to tell of a newer Moonreel (docs/12, The app).
import type { AppUpdate } from '../../api/bindings/AppUpdate';

export const UPDATES_PAGE = '/settings/updates';

export type Stage = 'none' | 'offer' | 'running' | 'installed' | 'failed';

export function stageOf({ state, offer }: AppUpdate): Stage {
  if (!offer) return 'none';
  switch (state.kind) {
    case 'downloading':
    case 'installing':
    case 'restarting':
      return 'running';
    case 'installed':
    case 'failed':
      return state.kind;
    default:
      return 'offer';
  }
}

/** What the banner said of which version. */
export interface Topic {
  version: string | undefined;
  stage: Stage;
}

export const topicOf = (update: AppUpdate): Topic => ({ version: update.offer?.version, stage: stageOf(update) });

/** The offer of a version stays away with whatever was put away of it. */
export const isPutAway = (away: Topic | null, { version, stage }: Topic) =>
  away !== null && away.version === version && (stage === away.stage || stage === 'offer');

/** What of it stays away now that there is this to tell: nothing once there is another version. */
export function stillAway(away: Topic | null, now: Topic): Topic | null {
  if (!away || now.stage === 'none' || isPutAway(away, now)) return away;
  // The second failure is told like the first.
  return away.version === now.version ? { ...away, stage: 'offer' } : null;
}
