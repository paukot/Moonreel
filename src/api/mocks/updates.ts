// SPDX-License-Identifier: GPL-3.0-or-later
// The updates of Moonreel itself, as the host tells them.
import { emit } from '@tauri-apps/api/event';
import type { AppOffer } from '../bindings/AppOffer';
import type { AppUpdate } from '../bindings/AppUpdate';

export const appOfferFixture: AppOffer = {
  version: '0.2.0',
  page: 'https://github.com/paukot/Moonreel/releases/tag/v0.2.0',
  can_install: true,
  skipped: false,
  changes: {
    version: '0.2.0',
    date: '2027-03-01',
    intro: ['A small version of a fixture.'],
    sections: [
      { kind: 'new', points: ['Something that was not there before.', 'And one more thing.'] },
      { kind: 'fixed', points: ['Something that did not work.'] },
    ],
  },
};

export interface AppUpdateScene {
  /** What is known at the start. */
  known?: Partial<AppUpdate>;
  /** What a check answers instead of what is known. */
  check?: () => unknown;
}

export function updatesMock({ known, check }: AppUpdateScene) {
  let update: AppUpdate = { state: { kind: 'idle' }, checked_at: Math.floor(Date.now() / 1000) - 3 * 3600, ...known };
  const tell = (change: Partial<AppUpdate>) => {
    update = { ...update, ...change };
    void emit('moonreel://updates/app', update);
    return update;
  };
  return {
    update: () => update,
    commands: {
      updates_check_app: () => {
        if (check) return check();
        return update.state.kind === 'off' ? update : tell({ checked_at: Math.floor(Date.now() / 1000) });
      },
      updates_skip_app: () => {
        if (update.offer) tell({ offer: { ...update.offer, skipped: true } });
        return null;
      },
    },
  };
}
