// SPDX-License-Identifier: GPL-3.0-or-later
import { create } from 'zustand';
import { MAIN_BAR } from './pages';

/** Whether the search lies over the page. */
export const useSearchStore = create<{ open: boolean }>(() => ({ open: false }));

/** Returns whether there is a search to open: setup and the player have none. */
export function openSearch(): boolean {
  if (!document.getElementById(MAIN_BAR)) return false;
  useSearchStore.setState({ open: true });
  return true;
}
