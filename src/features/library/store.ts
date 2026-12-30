// SPDX-License-Identifier: GPL-3.0-or-later
// How My List is looked at, kept while the app is open (docs/02, My List).
import { create } from 'zustand';
import type { LibraryStatus } from '../../api/bindings/LibraryStatus';
import type { Sort } from './arrange';

interface LibraryState {
  tab: LibraryStatus;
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
