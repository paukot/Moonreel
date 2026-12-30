// SPDX-License-Identifier: GPL-3.0-or-later
// What a controller can do with the focused element. The element says it itself, so that nothing
// has to be registered (docs/14, Controller mapping).
import type { AnilistId } from '../api/bindings/AnilistId';
import { isTextField } from '../app/useShortcuts';

export interface FocusedActions {
  types: boolean;
  /** The show it is of. X opens its list editor. */
  show: AnilistId | undefined;
  /** Start opens its menu. */
  menu: boolean;
}

export const canType = (focused: Element | null): focused is HTMLInputElement | HTMLTextAreaElement =>
  isTextField(focused) && !focused.matches(':read-only');

export function actionsOf(focused: Element | null): FocusedActions {
  const show = focused?.closest<HTMLElement>('[data-show]')?.dataset.show;
  const holder = focused?.closest<HTMLElement>('[data-nav-menu]');
  // The menu of a list is that of the item the focus is in.
  const item = focused?.closest('[aria-posinset]');
  return {
    types: canType(focused),
    show: show === undefined ? undefined : Number(show),
    menu: !!holder && (holder.dataset.navMenu !== 'items' || (!!item && holder.contains(item))),
  };
}
