// SPDX-License-Identifier: GPL-3.0-or-later
// The sign-ins that wait for the browser, which outlast the page they were started on, and what
// the user put off.
import { create } from 'zustand';
import type { LoginStart } from '../../api/bindings/LoginStart';
import type { TrackerKind } from '../../api/bindings/TrackerKind';

interface SignInState {
  waiting: Partial<Record<TrackerKind, LoginStart & { since: number }>>;
  /** The first sync is not asked about again before the next start, unless the user asks. */
  putOff: Partial<Record<TrackerKind, boolean>>;
}

export const useSignInStore = create<SignInState>(() => ({ waiting: {}, putOff: {} }));

export function signInStarted(login: LoginStart): void {
  useSignInStore.setState(({ waiting }) => ({
    waiting: { ...waiting, [login.tracker]: { ...login, since: Date.now() } },
  }));
}

export function signInOver(tracker: TrackerKind): void {
  useSignInStore.setState(({ waiting }) => ({ waiting: { ...waiting, [tracker]: undefined } }));
}

export function putOffFirstSync(tracker: TrackerKind, off: boolean): void {
  useSignInStore.setState(({ putOff }) => ({ putOff: { ...putOff, [tracker]: off } }));
}
