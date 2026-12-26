// SPDX-License-Identifier: GPL-3.0-or-later
// What was chosen or found out about a show while the app runs.
import { create } from 'zustand';
import type { Mode } from '../../api/bindings/Mode';

interface ShowState {
  /** Sub or dub as switched on the show page, by show. */
  modes: Partial<Record<string, Mode>>;
  /** Shows whose dub turned out not to be there, until their list is refreshed. */
  dubMissing: Partial<Record<string, boolean>>;
  /** The group of episodes of a long list that was chosen, by show. */
  ranges: Partial<Record<string, number>>;
  /** The earlier episodes that were asked about and left as they are, by show. */
  declined: Partial<Record<string, string>>;
  setMode: (show: string, mode: Mode) => void;
  setDubMissing: (show: string, missing: boolean) => void;
  setRange: (show: string, range: number) => void;
  decline: (show: string, episodes: string) => void;
}

export const useShowStore = create<ShowState>()((set) => ({
  modes: {},
  dubMissing: {},
  ranges: {},
  declined: {},
  setMode: (show, mode) => set(({ modes }) => ({ modes: { ...modes, [show]: mode } })),
  setDubMissing: (show, missing) => set(({ dubMissing }) => ({ dubMissing: { ...dubMissing, [show]: missing } })),
  setRange: (show, range) => set(({ ranges }) => ({ ranges: { ...ranges, [show]: range } })),
  decline: (show, episodes) => set(({ declined }) => ({ declined: { ...declined, [show]: episodes } })),
}));
