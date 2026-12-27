// SPDX-License-Identifier: GPL-3.0-or-later
import { Bookmark, Compass, Download, History, House, Settings } from 'lucide-react';

/** The pages of the top bar, in the order of docs/02. */
export const PAGES = [
  { path: '/', label: 'home', Icon: House },
  { path: '/browse', label: 'browse', Icon: Compass },
  { path: '/watchlist', label: 'watchlist', Icon: Bookmark },
  { path: '/downloads', label: 'downloads', Icon: Download },
  { path: '/history', label: 'history', Icon: History },
] as const;

/** At the other end of the bar. */
export const SETTINGS = { path: '/settings', label: 'settings', Icon: Settings } as const;

export type Page = (typeof PAGES)[number] | typeof SETTINGS;

/** The pages whose address goes on with a page of theirs. */
const WITH_PAGES = new Set<string>(['/downloads', '/settings']);

/** Whether the address is that of a page, or of something that belongs to it. */
export const isCurrent = ({ path }: Page, pathname: string) =>
  pathname === path ||
  // What was searched for is a part of browsing: it has no item of its own.
  (path === '/browse' && pathname === '/search') ||
  (WITH_PAGES.has(path) && pathname.startsWith(`${path}/`));

/** Whether the address belongs to a page of the bar, where Back has nowhere further to go. */
export const onPage = (pathname: string) => [...PAGES, SETTINGS].some((page) => isCurrent(page, pathname));
