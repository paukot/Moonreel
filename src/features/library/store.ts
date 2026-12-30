// SPDX-License-Identifier: GPL-3.0-or-later
// How My List is looked at, kept while the app is open (docs/02, My List).
import { create } from 'zustand';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import type { Sort } from './arrange';

/** A list, or a collection by its name. */
export type Tab = LibraryStatus | `collection:${string}`;

const COLLECTION = 'collection:';

export const collectionTab = (name: string): Tab => `${COLLECTION}${name}`;

/** The collection a tab is of. Nothing for a list. */
export const collectionOf = (tab: Tab) => (tab.startsWith(COLLECTION) ? tab.slice(COLLECTION.length) : undefined);

interface LibraryState {
  tab: Tab;
  sort: Sort;
  view: 'grid' | 'list' | 'table';
  filter: string;
  onDiskOnly: boolean;
}

export const useLibraryStore = create<LibraryState>()(() => ({
  tab: 'watching',
  sort: 'watched',
  view: 'grid',
  filter: '',
  onDiskOnly: false,
}));
