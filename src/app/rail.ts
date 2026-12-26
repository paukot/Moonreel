// SPDX-License-Identifier: GPL-3.0-or-later
import { Bookmark, History, House, Search, Settings } from 'lucide-react';

/** The screens of the rail that exist, in the order of docs/02: Settings at the bottom. */
export const RAIL = [
  { path: '/', label: 'home', Icon: House },
  { path: '/search', label: 'search', Icon: Search },
  { path: '/watchlist', label: 'watchlist', Icon: Bookmark },
  { path: '/history', label: 'history', Icon: History },
  { path: '/settings', label: 'settings', Icon: Settings },
] as const;

/** Whether the address is that of a screen of the rail, or of one of its pages. */
export const onRail = (pathname: string) =>
  RAIL.some(({ path }) => pathname === path || (path === '/settings' && pathname.startsWith('/settings/')));
