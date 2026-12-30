// SPDX-License-Identifier: GPL-3.0-or-later
import { create } from 'zustand';

/** Where a paged row was left. */
export interface RailPlace {
  /** The first card in the view, counted from zero. */
  first: number;
  /** The card that had the focus last, by its key. */
  card?: string;
}

/** How each rail of each visit was left, so that Back finds it so. */
export const useRailStore = create<{
  /** In pixels. */
  left: Record<string, number>;
  places: Record<string, RailPlace>;
}>(() => ({ left: {}, places: {} }));
