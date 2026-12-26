// SPDX-License-Identifier: GPL-3.0-or-later
// What was chosen or found out about a show while the app runs.
import { create } from 'zustand';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { Mode } from '../../api/bindings/Mode';

interface ShowState {
  /** Sub or dub as switched on the show page, by show. */
  modes: Partial<Record<string, Mode>>;
  /** Shows whose dub turned out not to be there, until their list is refreshed. */
  dubMissing: Partial<Record<string, boolean>>;
  /** The group of episodes of a long list that was chosen, by show. */
  ranges: Partial<Record<string, number>>;
  /** The episodes that are not asked about: left as they are, or marked unwatched. By show. */
  declined: Partial<Record<string, ReadonlySet<EpisodeNumber>>>;
  /** The show page on screen, and how its "Wrong show?" is opened from outside it. */
  page: { show: string; askMatch: () => void } | null;
  setMode: (show: string, mode: Mode) => void;
  setDubMissing: (show: string, missing: boolean) => void;
  setRange: (show: string, range: number) => void;
  decline: (show: string, episodes: readonly EpisodeNumber[]) => void;
  /** A show goes on under another name: what was kept under the old one moves there. */
  rename: (from: string, to: string) => void;
}

function moved<T>(by: Partial<Record<string, T>>, from: string, to: string): Partial<Record<string, T>> {
  if (!(from in by)) return by;
  const { [from]: kept, ...others } = by;
  return { ...others, [to]: kept };
}

export const useShowStore = create<ShowState>()((set) => ({
  modes: {},
  dubMissing: {},
  ranges: {},
  declined: {},
  page: null,
  setMode: (show, mode) => set(({ modes }) => ({ modes: { ...modes, [show]: mode } })),
  setDubMissing: (show, missing) => set(({ dubMissing }) => ({ dubMissing: { ...dubMissing, [show]: missing } })),
  setRange: (show, range) => set(({ ranges }) => ({ ranges: { ...ranges, [show]: range } })),
  decline: (show, episodes) =>
    set(({ declined }) => ({
      declined: { ...declined, [show]: new Set([...(declined[show] ?? []), ...episodes]) },
    })),
  rename: (from, to) =>
    set(({ modes, dubMissing, ranges, declined }) => ({
      modes: moved(modes, from, to),
      dubMissing: moved(dubMissing, from, to),
      ranges: moved(ranges, from, to),
      declined: moved(declined, from, to),
    })),
}));
