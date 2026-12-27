// SPDX-License-Identifier: GPL-3.0-or-later
// The updates of Moonreel itself, as the host tells them.
import { emit } from '@tauri-apps/api/event';
import type { AppOffer } from '../bindings/AppOffer';
import type { AppUpdate } from '../bindings/AppUpdate';
import type { CommandError } from '../bindings/CommandError';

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
  /** What the restart would stop. */
  busy?: { downloads: number; playing: number };
}

export function updatesMock({ known, check, busy }: AppUpdateScene) {
  let update: AppUpdate = {
    state: { kind: 'idle' },
    checked_at: Math.floor(Date.now() / 1000) - 3 * 3600,
    answered: true,
    ...known,
  };
  const tell = (change: Partial<AppUpdate>) => {
    update = { ...update, ...change };
    void emit('moonreel://updates/app', update);
    return update;
  };
  const asks = (confirmed: unknown) => {
    if (!busy || confirmed === true) return undefined;
    const error: CommandError = { code: 'updates.app_busy', params: busy, retryable: false };
    return Promise.reject(error);
  };
  return {
    update: () => update,
    /** What was known is of the other channel. */
    channelChanged: () => {
      const isAtRest = update.state.kind === 'idle';
      if (update.state.kind !== 'off') {
        tell({ checked_at: undefined, answered: false, offer: isAtRest ? undefined : update.offer });
      }
    },
    commands: {
      updates_check_app: () => {
        if (check) return check();
        return update.state.kind === 'off'
          ? update
          : tell({
              checked_at: Math.floor(Date.now() / 1000),
              answered: true,
              // Why an installation failed goes with the answer.
              state: update.state.kind === 'failed' ? { kind: 'idle' } : update.state,
            });
      },
      updates_install_app: ({ confirmed }: Record<string, unknown>) => {
        const question = asks(confirmed);
        if (question) return question;
        // It stays halfway, where it can be looked at and cancelled.
        tell({ state: { kind: 'downloading', received: 64_000_000, total: 162_000_000 } });
        return null;
      },
      updates_restart_app: ({ confirmed }: Record<string, unknown>) => {
        const question = asks(confirmed);
        if (question) return question;
        if (update.state.kind === 'installed') tell({ state: { kind: 'restarting' } });
        return null;
      },
      updates_cancel_app: () => {
        if (update.state.kind === 'downloading') tell({ state: { kind: 'idle' } });
        return null;
      },
      updates_skip_app: () => {
        if (update.offer) tell({ offer: { ...update.offer, skipped: true } });
        return null;
      },
    },
  };
}
