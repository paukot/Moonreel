// SPDX-License-Identifier: GPL-3.0-or-later
// Where a direction leads, for a controller and for the arrow keys (docs/14-i18n-and-accessibility.md,
// Spatial navigation): a pure choice among rectangles, and the reading of them from the page.
import { uncovered } from '../components/uncovered';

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
  /** Reached only by who comes straight at it. */
  passed?: boolean;
}

const HORIZONTAL: ReadonlySet<Direction> = new Set(['left', 'right']);

const FOCUSABLE_SELECTOR = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled]):not([type="hidden"])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"]):not([aria-disabled="true"]):not([role="tabpanel"])',
  '[role="menuitem"]',
].join(', ');

/**
 * Picks the next focusable in `direction` from `current` using the docs/14 scoring rule:
 * `distanceAlong + 2 * distanceAcross`, where `distanceAcross` is 0 when the two rectangles
 * overlap on the perpendicular axis. Left and right keep to the same line, so there it has to be 0.
 * Up and down jump over nothing: what lies wholly before the one chosen comes first, however far to
 * the side. Ties break by candidate (DOM) order.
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
  const aside: { candidate: SpatialCandidate<T>; along: number; across: number }[] = [];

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

    if (across > 0 && HORIZONTAL.has(direction)) continue;
    if (across > 0 && !candidate.passed) aside.push({ candidate, along, across });
    const score = along + 2 * across;
    if (score < bestScore) {
      bestScore = score;
      best = candidate;
    }
  }

  if (!best) return null;
  const { top, bottom } = best.rect;
  const before = aside.filter(({ candidate: { rect } }) =>
    direction === 'down' ? rect.bottom <= top : direction === 'up' && rect.top >= bottom,
  );
  before.sort((a, b) => a.along - b.along || a.across - b.across);
  return before[0]?.candidate ?? best;
}

function overlapOrGap(aStart: number, aEnd: number, bStart: number, bEnd: number, aMid: number, bMid: number): number {
  if (aStart < bEnd && bStart < aEnd) return 0;
  return Math.abs(aMid - bMid);
}

/** Returns the active focus trap if a dialog, menu, or OSK is open, otherwise `document`. */
export function activeNavScope(root: ParentNode = document): ParentNode {
  // The keyboard lies over the dialog whose field it writes into, and stands in it.
  const keyboard = root.querySelector('[data-nav-trap][data-open]');
  const layers = root.querySelectorAll(
    ':is([role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"])[data-open]',
  );
  return keyboard ?? layers[layers.length - 1] ?? root;
}

/** Whether motion is reduced, by the system or by the setting (docs/18). */
const isStill = () => document.documentElement.dataset.motion === 'reduced';

/**
 * What holds together. Left and Right leave a `row` for nothing, and a direction that comes back to
 * a group finds the place it was left at. The screen is one too: what of it lies under the bar comes
 * before the bar.
 */
const GROUP = 'main, [data-nav-group], [role="tablist"], [role="radiogroup"]';
const ROW = '[data-nav-group="row"]';

/** Where only one member is a stop for the Tab key, and a direction reaches the others too. */
const ROVING = '[data-nav-roving], [role="tablist"], [role="radiogroup"], [role="menu"], [role="listbox"]';

/** A slider with two handles. */
const HANDLES = '[data-nav-handles]';

/** A title that leads to the whole of its row. In the way of every step down, it would double them. */
const TITLE = 'h2 a';

/** Where each group was left. An element that is gone is forgotten with it. */
const places = new WeakMap<Element, HTMLElement>();

function toRect(el: Element): Rect {
  const r = el.getBoundingClientRect();
  return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, width: r.width, height: r.height };
}

/** The controls that can take the focus, with where they are. Each is measured once. */
function controlsOf(scope: ParentNode): Map<HTMLElement, Rect> {
  const found = new Map<HTMLElement, Rect>();
  for (const el of scope.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)) {
    if (el.getAttribute('aria-hidden') === 'true' || (el.tabIndex < 0 && !el.closest(ROVING))) continue;
    const rect = toRect(el);
    if (rect.width <= 0 || rect.height <= 0 || getComputedStyle(el).visibility === 'hidden') continue;
    found.set(el, rect);
  }
  return found;
}

/** The nearest group around an element, itself included, else the scope. */
function groupOf(el: Element | null, scope: ParentNode): ParentNode {
  const group = el?.closest(GROUP);
  return group && group !== scope && scope.contains(group) ? group : scope;
}

function focusOn(el: HTMLElement): void {
  el.focus({ focusVisible: true });
  el.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
}

/** One question of where a direction leads, over what the page looks like now. */
class Move {
  readonly controls: Map<HTMLElement, Rect>;
  private readonly from: Rect;
  private readonly direction: Direction;
  private readonly view: { top: number; bottom: number };

  constructor(scope: ParentNode, from: Rect, direction: Direction, view: { top: number; bottom: number }) {
    this.controls = controlsOf(scope);
    this.from = from;
    this.direction = direction;
    this.view = view;
  }

  /** Where a group is seen: a list that is mostly scrolled away counts for what is left of it. */
  private seen(group: Element): Rect {
    const rect = toRect(group);
    const top = Math.max(rect.top, this.view.top);
    const bottom = Math.min(rect.bottom, this.view.bottom);
    return bottom > top ? { ...rect, top, bottom, height: bottom - top } : rect;
  }

  /** The best of what is in `level`, whose inner groups count as one each. */
  within(level: ParentNode, leaving: Element | null): HTMLElement | null {
    const units = new Set<HTMLElement>();
    for (const control of this.controls.keys()) {
      if (!level.contains(control)) continue;
      let unit = control;
      for (let group = groupOf(control, level); group !== level;) {
        unit = group as HTMLElement;
        group = groupOf(unit.parentElement, level);
      }
      if (!leaving || !unit.contains(leaving)) units.add(unit);
    }
    const candidates: SpatialCandidate<HTMLElement>[] = [];
    for (const item of units) {
      candidates.push({ item, rect: this.controls.get(item) ?? this.seen(item), passed: item.matches(TITLE) });
    }
    const best = findNextFocusable(this.from, candidates, this.direction)?.item;
    return best ? this.enter(best) : null;
  }

  private enter(unit: HTMLElement): HTMLElement | null {
    if (this.controls.has(unit)) return unit;
    if (unit.matches(ROVING)) {
      for (const control of this.controls.keys()) {
        if (control.tabIndex === 0 && unit.contains(control)) return control;
      }
    }
    const left = places.get(unit);
    if (left && this.controls.has(left) && unit.contains(left)) return left;
    const members = [...this.controls.keys()].filter((control) => unit.contains(control));
    const current = members.find((control) => control.hasAttribute('aria-current'));
    // One whose middle is not beyond the edge is still in the group that was chosen.
    return current ?? this.within(unit, null) ?? members[0] ?? null;
  }
}

const scrolls = (el: Element) =>
  el.scrollHeight > el.clientHeight && /auto|scroll/.test(getComputedStyle(el).overflowY);

/**
 * What scrolls the content around an element. Around a button at the foot of a dialog nothing does:
 * there it is the content above it, and on the screen it is the screen itself.
 */
export function scrollerOf(el: Element | null, scope: ParentNode = activeNavScope()): HTMLElement | null {
  for (let at = el; at && scope.contains(at); at = at.parentElement) if (scrolls(at)) return at as HTMLElement;
  if (scope === document) return document.querySelector('main');
  return [...scope.querySelectorAll<HTMLElement>('*')].find(scrolls) ?? null;
}

/** Scrolls it, if there is anything left to scroll that way. */
export function scrollView(scroller: HTMLElement | null, by: number): boolean {
  if (!scroller) return false;
  const left = by < 0 ? scroller.scrollTop : scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop;
  if (left < 1) return false;
  scroller.scrollBy({ top: by, behavior: isStill() ? 'auto' : 'smooth' });
  return true;
}

const AWAY: Record<Direction, string> = { up: '0 -4px', down: '0 4px', left: '-4px 0', right: '4px 0' };

/** There is nothing that way (DESIGN.md, Motion). */
function bump(el: HTMLElement, direction: Direction): void {
  if (isStill()) return;
  const style = getComputedStyle(el);
  el.animate?.([{ translate: '0 0' }, { translate: AWAY[direction] }, { translate: '0 0' }], {
    duration: parseFloat(style.getPropertyValue('--duration-base')) || 0,
    easing: style.getPropertyValue('--ease-standard').trim() || 'linear',
  });
}

/** Focuses the first control of the screen, or of what is open over it, unless that names another. */
export function focusFirst(scope: ParentNode = activeNavScope()): boolean {
  const controls = [...controlsOf(scope).keys()];
  const first =
    controls.find((control) => control.matches(scope === document ? 'main *' : '[data-nav-start]')) ?? controls[0];
  if (first) focusOn(first);
  return first !== undefined;
}

const PLAYER = '[data-nav-player]';

/** Whether something plays that is not the screen itself, whose controls lie over the foot of it. */
export const hasPlayer = () => document.querySelector(PLAYER) !== null;

/** To the controls of what plays, and from there back to the place on the screen. */
export function switchToPlayer(): void {
  const player = document.querySelector(PLAYER);
  const main = document.querySelector('main');
  const active = document.activeElement;
  if (!player) return;
  if (player.contains(active)) {
    const left = main && places.get(main);
    if (left?.isConnected) focusOn(left);
    else focusFirst();
    return;
  }
  if (main && active instanceof HTMLElement && main.contains(active)) places.set(main, active);
  focusFirst(player);
}

/**
 * Moves the focus in `direction` within what is open: inside the group first, then out of it to the
 * next one. With nothing near, the view scrolls. Returns whether anything moved.
 */
export function moveSpatialFocus(direction: Direction, { repeat = false } = {}): boolean {
  const scope = activeNavScope();
  const active = document.activeElement;
  if (!(active instanceof HTMLElement) || active === document.body || active === scope || !scope.contains(active)) {
    return focusFirst(scope);
  }

  const vertical = !HORIZONTAL.has(direction);
  const scroller = scrollerOf(active, scope);
  const view = scroller ? uncovered(scroller) : { top: 0, bottom: window.innerHeight };
  const step = (direction === 'up' ? -1 : 1) * ((view.bottom - view.top) / 2);

  let from = toRect(active);
  // The view was scrolled away from it: the next one is looked for in what is seen.
  if (vertical && scroller?.contains(active) && (from.bottom <= view.top || from.top >= view.bottom)) {
    const edge = direction === 'down' ? view.top : view.bottom;
    from = { ...from, top: edge, bottom: edge, height: 0 };
  }

  const move = new Move(scope, from, direction, view);
  // The Tab key also stops at a whole tab, whose controls are not beyond it but in it.
  const inside = [...move.controls.keys()].find((control) => control !== active && active.contains(control));
  // Two handles of a slider are one above the other, or the second would never be come to.
  const slider = vertical ? active.closest(HANDLES) : null;
  const handles = slider ? [...slider.querySelectorAll<HTMLElement>('input')] : [];
  const handle = handles[handles.indexOf(active as HTMLInputElement) + (direction === 'down' ? 1 : -1)];
  let next: HTMLElement | null = (direction === 'down' && inside) || handle || null;
  for (let level = groupOf(active, scope); !next; level = groupOf((level as Element).parentElement, scope)) {
    if (level !== scope) places.set(level as Element, active);
    next = move.within(level, active);
    if (next || level === scope || (!vertical && (level as Element).matches(ROW))) break;
  }

  if (next && vertical && scroller?.contains(next)) {
    const { top, bottom } = move.controls.get(next)!;
    const away = direction === 'down' ? top - view.bottom : view.top - bottom;
    // There is something to read before it.
    if (away > Math.abs(step) && scrollView(scroller, step)) return true;
  }
  if (next) {
    focusOn(next);
    return true;
  }
  if (vertical && scrollView(scroller, step)) return true;
  // A held direction would shake it.
  if (!repeat) bump(active, direction);
  return false;
}
