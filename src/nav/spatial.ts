// SPDX-License-Identifier: GPL-3.0-or-later
// Pure spatial navigation over rectangles (docs/14-i18n-and-accessibility.md, Spatial navigation).

export type Direction = 'up' | 'down' | 'left' | 'right';

export interface Rect {
  left: number;
  top: number;
  right: number;
  bottom: number;
  width: number;
  height: number;
}

export interface SpatialCandidate<T = HTMLElement> {
  item: T;
  rect: Rect;
}

const FOCUSABLE_SELECTOR = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled]):not([type="hidden"])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"]):not([aria-disabled="true"])',
  '[role="menuitem"]',
].join(', ');

/**
 * Picks the next focusable in `direction` from `current` using the docs/14 scoring rule:
 * `distanceAlong + 2 * distanceAcross`, where `distanceAcross` is 0 when the two rectangles
 * overlap on the perpendicular axis. Ties break by candidate (DOM) order.
 */
export function findNextFocusable<T>(
  current: Rect,
  candidates: readonly SpatialCandidate<T>[],
  direction: Direction,
): SpatialCandidate<T> | null {
  const curCx = (current.left + current.right) / 2;
  const curCy = (current.top + current.bottom) / 2;

  let best: SpatialCandidate<T> | null = null;
  let bestScore = Number.POSITIVE_INFINITY;

  for (const candidate of candidates) {
    const { rect } = candidate;
    if (rect.width <= 0 || rect.height <= 0) continue;

    const cx = (rect.left + rect.right) / 2;
    const cy = (rect.top + rect.bottom) / 2;

    let along: number;
    let across: number;

    switch (direction) {
      case 'right': {
        if (cx <= current.right) continue;
        along = Math.max(0, rect.left - current.right);
        across = overlapOrGap(current.top, current.bottom, rect.top, rect.bottom, curCy, cy);
        break;
      }
      case 'left': {
        if (cx >= current.left) continue;
        along = Math.max(0, current.left - rect.right);
        across = overlapOrGap(current.top, current.bottom, rect.top, rect.bottom, curCy, cy);
        break;
      }
      case 'down': {
        if (cy <= current.bottom) continue;
        along = Math.max(0, rect.top - current.bottom);
        across = overlapOrGap(current.left, current.right, rect.left, rect.right, curCx, cx);
        break;
      }
      case 'up': {
        if (cy >= current.top) continue;
        along = Math.max(0, current.top - rect.bottom);
        across = overlapOrGap(current.left, current.right, rect.left, rect.right, curCx, cx);
        break;
      }
    }

    const score = along + 2 * across;
    if (score < bestScore) {
      bestScore = score;
      best = candidate;
    }
  }

  return best;
}

function overlapOrGap(aStart: number, aEnd: number, bStart: number, bEnd: number, aMid: number, bMid: number): number {
  if (aStart < bEnd && bStart < aEnd) return 0;
  return Math.abs(aMid - bMid);
}

/** Returns the active focus trap if a dialog, menu, or OSK is open, otherwise `document`. */
export function activeNavScope(root: ParentNode = document): ParentNode {
  const traps = root.querySelectorAll(
    '[data-nav-trap][data-open], :is([role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"])[data-open]',
  );
  if (traps.length > 0) return traps[traps.length - 1] ?? root;
  return root;
}

function toRect(el: HTMLElement): Rect {
  const r = el.getBoundingClientRect();
  return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, width: r.width, height: r.height };
}

function isVisibleFocusable(el: HTMLElement): boolean {
  if (el.hasAttribute('disabled') && el.getAttribute('role') !== 'menuitem') return false;
  if (el.getAttribute('aria-hidden') === 'true') return false;
  const style = window.getComputedStyle(el);
  if (style.display === 'none' || style.visibility === 'hidden') return false;
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0;
}

/** Moves DOM focus spatially in `direction` within the active scope. Returns true if focus moved. */
export function moveSpatialFocus(direction: Direction, root: ParentNode = document): boolean {
  const scope = activeNavScope(root);
  const all = Array.from(scope.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(isVisibleFocusable);
  if (all.length === 0) return false;

  const active = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  if (!active || !all.includes(active)) {
    const first = all[0];
    if (!first) return false;
    first.focus();
    first.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
    return true;
  }

  const currentRect = toRect(active);
  const candidates: SpatialCandidate<HTMLElement>[] = all
    .filter((el) => el !== active)
    .map((item) => ({ item, rect: toRect(item) }));

  const next = findNextFocusable(currentRect, candidates, direction);
  if (!next) return false;

  next.item.focus();
  next.item.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
  return true;
}
