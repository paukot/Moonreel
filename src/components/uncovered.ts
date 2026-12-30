// SPDX-License-Identifier: GPL-3.0-or-later
/**
 * The part of the screen's scroll area that is seen: the bar lies over its top and the mini player
 * over its foot, and its scroll padding is what they cover of it.
 */
export function uncovered(scroller: Element): { top: number; bottom: number } {
  const { top, bottom } = scroller.getBoundingClientRect();
  const { scrollPaddingTop, scrollPaddingBottom } = getComputedStyle(scroller);
  return { top: top + (parseFloat(scrollPaddingTop) || 0), bottom: bottom - (parseFloat(scrollPaddingBottom) || 0) };
}
