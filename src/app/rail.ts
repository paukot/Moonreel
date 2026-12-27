// SPDX-License-Identifier: GPL-3.0-or-later
import { Bookmark, Download, History, House, Search, Settings } from 'lucide-react';

/** The screens of the rail that exist, in the order of docs/02: Settings at the bottom. */
export const RAIL = [
  { path: '/', label: 'home', Icon: House },
  { path: '/search', label: 'search', Icon: Search },
  { path: '/watchlist', label: 'watchlist', Icon: Bookmark },
  { path: '/downloads', label: 'downloads', Icon: Download },
  { path: '/history', label: 'history', Icon: History },
  { path: '/settings', label: 'settings', Icon: Settings },
] as const;

/** The screens whose address goes on with a page of theirs. */
const WITH_PAGES = new Set<string>(['/downloads', '/settings']);

/** Whether the address is that of a screen of the rail, or of one of its pages. */
export const onRail = (pathname: string) =>
  RAIL.some(({ path }) => pathname === path || (WITH_PAGES.has(path) && pathname.startsWith(`${path}/`)));
