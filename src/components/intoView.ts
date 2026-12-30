// SPDX-License-Identifier: GPL-3.0-or-later
import type { FocusEvent } from 'react';
import { uncovered } from './uncovered';

/**
 * The room kept around a card that a key brought the focus to: that of one poster card, around a
 * wide card too (docs/14).
 */
export const CARD_MARGIN = 'scroll-m-41 controller:scroll-m-50';

/** The same above and below only, for a row that comes to rest at the edge of a card by itself. */
export const CARD_MARGIN_Y = 'scroll-my-41 controller:scroll-my-50';

/** Whether the top of the page is seen with the whole card. From a sofa it says where the card belongs. */
function fitsAtTop(card: HTMLElement, scroller: HTMLElement): boolean {
  return card.getBoundingClientRect().bottom + scroller.scrollTop <= uncovered(scroller).bottom;
}

/** Whether a key or a controller brought the focus, which a browser knows only of keys. */
export const cameByKey = (target: Element) =>
  target.matches(':focus-visible') || document.documentElement.dataset.input === 'controller';

/** Whether the card and the room around it fit between the bars. If not, the middle shows it whole. */
function hasRoom(card: HTMLElement): boolean {
  const scroller = card.closest('main');
  if (!scroller) return true;
  const { top, bottom } = uncovered(scroller);
  const { scrollMarginTop, scrollMarginBottom } = getComputedStyle(card);
  const room = (parseFloat(scrollMarginTop) || 0) + (parseFloat(scrollMarginBottom) || 0);
  return card.offsetHeight + room <= bottom - top;
}

/**
 * A key brought the focus here: the card is brought into view, whole and clear of a row's faded
 * edge. A press of the pointer moves nothing, or the card would slide from under it.
 */
export function bringIntoView({ currentTarget, target }: FocusEvent<HTMLElement>) {
  // A menu of the card is drawn elsewhere, and is no part of it on the page.
  if (!currentTarget.contains(target) || !cameByKey(target)) return;
  const scroller = currentTarget.closest('main');
  if (scroller && document.documentElement.dataset.input === 'controller' && fitsAtTop(currentTarget, scroller)) {
    scroller.scrollTop = 0;
    return;
  }
  currentTarget.scrollIntoView?.({ block: hasRoom(currentTarget) ? 'nearest' : 'center', inline: 'nearest' });
}
