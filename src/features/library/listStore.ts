// SPDX-License-Identifier: GPL-3.0-or-later
// What is asked about a show of a list, over whatever page is open (docs/02, List editor).
import { create } from 'zustand';
import type { AnilistId } from '../../api/bindings/AnilistId';

interface Editing {
  show: AnilistId;
  open: boolean;
  /** Each opening is a form of its own. */
  openings: number;
  /** Where the focus goes on closing, where the opener may be gone by then. */
  returnFocus?: () => HTMLElement | null;
}

interface Again {
  show: AnilistId;
  title: string;
  /** Plays what was asked for. */
  go: () => void;
}

interface ListState {
  editing: Editing | null;
  /** Waits for the answer to "Watch again?". */
  again: Again | null;
  /** The completed shows of which only an episode was wanted. They are not asked about twice. */
  onlyLooked: ReadonlySet<AnilistId>;
}

export const useListStore = create<ListState>()(() => ({ editing: null, again: null, onlyLooked: new Set() }));

export const editEntry = (show: AnilistId, returnFocus?: Editing['returnFocus']) =>
  useListStore.setState(({ editing }) => ({
    editing: { show, returnFocus, open: true, openings: (editing?.openings ?? 0) + 1 },
  }));

export const closeEditor = () =>
  useListStore.setState(({ editing }) => ({ editing: editing && { ...editing, open: false } }));
