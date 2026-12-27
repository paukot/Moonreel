// SPDX-License-Identifier: GPL-3.0-or-later
// What there is to tell of a newer Moonreel (docs/12, The app).
import type { AppUpdate } from '../../api/bindings/AppUpdate';

export const ABOUT_PAGE = '/settings/about';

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

/** Another one when there is something else to tell, so that what was put away comes back. */
export const topicOf = (update: AppUpdate) => `${stageOf(update)} ${update.offer?.version ?? ''}`;
