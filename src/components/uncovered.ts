// SPDX-License-Identifier: GPL-3.0-or-later
/**
 * The part of the screen's scroll area that is seen: the bars lie over its top, and
 * `scroll-padding-top` is what they cover of it.
 */
export function uncovered(scroller: Element): { top: number; bottom: number } {
  const { top, bottom } = scroller.getBoundingClientRect();
  return { top: top + (parseFloat(getComputedStyle(scroller).scrollPaddingTop) || 0), bottom };
}
