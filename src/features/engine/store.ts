// SPDX-License-Identifier: GPL-3.0-or-later
import { create } from 'zustand';
import type { Topic } from '../updates/state';
import type { Advice } from './state';

/** What was put away in this run. */
interface PutAway {
  /** What the health banner offered then. */
  health: Advice['kind'] | null;
  /** The IDs of the project's messages. */
  messages: readonly string[];
  /** What was told of a newer Moonreel. */
  update: Topic | null;
}

export const useBannerStore = create<PutAway>(() => ({ health: null, messages: [], update: null }));
