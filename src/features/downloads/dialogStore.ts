// SPDX-License-Identifier: GPL-3.0-or-later
// What the download dialog was asked for. It is mounted once, outside the screens: a card's
// menu that asks for it is gone at once.
import { create } from 'zustand';
import type { EpisodeNumber } from '../../api/bindings/EpisodeNumber';
import type { WantedShow } from '../../api/bindings/WantedShow';

export type Choice = 'episode' | 'selected' | 'range' | 'all' | 'unwatched';

export interface Ask {
  show: WantedShow;
  title: string;
  choice: Choice;
  /** The episode it was asked at. Without one, the next to watch. */
  episode?: EpisodeNumber;
  selected?: readonly EpisodeNumber[];
  /** Where the focus goes on closing. */
  returnFocus?: () => HTMLElement | null | undefined;
}

interface DialogStore {
  /** Kept after closing, for the dialog to go with its words. */
  asked?: Ask & { serial: number };
  open: boolean;
  ask: (ask: Ask) => void;
  close: () => void;
}

export const useDownloadDialog = create<DialogStore>()((set) => ({
  open: false,
  ask: (ask) => set(({ asked }) => ({ open: true, asked: { ...ask, serial: (asked?.serial ?? 0) + 1 } })),
  close: () => set({ open: false }),
}));
