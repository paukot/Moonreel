// SPDX-License-Identifier: GPL-3.0-or-later
import { createContext } from 'react';
import { create } from 'zustand';

export interface OpenPreview {
  /** The list it belongs to. */
  list: string;
  /** The item it is of. */
  key: string;
  /** Its place in the list, and in it the card the preview grows out of. */
  item: Element;
  card: HTMLElement;
  /** In pixels. */
  width: number;
  /** How large it begins, by its own size. */
  from: number;
  /** A key opened it, so it has the focus. */
  byKey: boolean;
}

/** The one preview that is open, whichever list it belongs to. */
export const usePreviewStore = create<{ open?: OpenPreview }>(() => ({}));

/** What a preview tells what is drawn in it. */
export const Preview = createContext<{
  /** For the element that names the preview. */
  titleId?: string;
  /** Closes it, and gives the focus to its card. */
  close: () => void;
}>({ close: () => undefined });

/** The least width of the content, in rem, from which there is room for a preview: that of `sm`. */
export const PREVIEW_FROM_REM = 56;

/**
 * Whether cards have a preview now: not in controller mode, nor in the narrowest layout, where a
 * card opens the quick view. Asked when it matters, so that nothing has to follow the window.
 */
export function hasPreviews(): boolean {
  const root = document.documentElement;
  const rem = parseFloat(getComputedStyle(root).fontSize) || 16;
  return root.dataset.input !== 'controller' && window.innerWidth >= PREVIEW_FROM_REM * rem;
}
