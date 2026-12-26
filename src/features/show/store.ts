// SPDX-License-Identifier: GPL-3.0-or-later
// What was chosen or found out about a show while the app runs.
import { create } from 'zustand';
import type { Mode } from '../../api/bindings/Mode';

interface ShowState {
  /** Sub or dub as switched on the show page, by show. */
  modes: Partial<Record<string, Mode>>;
  /** Shows whose dub turned out not to be there, until their list is refreshed. */
  dubMissing: Partial<Record<string, boolean>>;
  setMode: (show: string, mode: Mode) => void;
  setDubMissing: (show: string, missing: boolean) => void;
}

export const useShowStore = create<ShowState>()((set) => ({
  modes: {},
  dubMissing: {},
  setMode: (show, mode) => set(({ modes }) => ({ modes: { ...modes, [show]: mode } })),
  setDubMissing: (show, missing) => set(({ dubMissing }) => ({ dubMissing: { ...dubMissing, [show]: missing } })),
}));
