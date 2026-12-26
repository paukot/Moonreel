// SPDX-License-Identifier: GPL-3.0-or-later
import { create } from 'zustand';

/** How far each rail of each visit was scrolled, so that Back finds it as it was left. */
export const useRailStore = create<{ left: Record<string, number> }>(() => ({ left: {} }));
