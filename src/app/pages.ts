// SPDX-License-Identifier: GPL-3.0-or-later
import { Bookmark, Calendar, Compass, HardDrive, History, House } from 'lucide-react';

/**
 * The pages of the bar, in the order of docs/02. The numbered shortcuts and the shoulder buttons of
 * a controller go by the same order.
 */
export const PAGES = [
  { path: '/', label: 'home', Icon: House },
  { path: '/library', label: 'library', Icon: HardDrive },
  { path: '/discover', label: 'discover', Icon: Compass },
  { path: '/schedule', label: 'schedule', Icon: Calendar },
  { path: '/watchlist', label: 'watchlist', Icon: Bookmark },
  { path: '/history', label: 'history', Icon: History },
] as const;

export type Page = (typeof PAGES)[number];

/** Whether the address is that of a page, or of something that belongs to it. */
export const isCurrent = ({ path }: Page, pathname: string) =>
  pathname === path ||
  // What was searched for is a part of discovering: it has no item of its own.
  (path === '/discover' && (pathname === '/search' || pathname === '/browse'));

/** The settings, whose address goes on with a page of theirs. They are in the menu at the end of the bar. */
export const inSettings = (pathname: string) => pathname === '/settings' || pathname.startsWith('/settings/');

/** Whether the address belongs to an item of the bar, where Back has nowhere further to go. */
export const onPage = (pathname: string) => inSettings(pathname) || PAGES.some((page) => isCurrent(page, pathname));

export const MAIN_BAR = 'main-bar';

/** Focuses the item of the bar that leads to where we are: a page, or the menu that holds it. */
export function focusCurrentItem(): void {
  for (const item of document.querySelectorAll<HTMLElement>(`#${MAIN_BAR} [aria-current]`)) {
    item.focus();
    // The bar has one form for each width, and the other forms are not drawn.
    if (document.activeElement === item) return;
  }
}
