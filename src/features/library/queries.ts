// SPDX-License-Identifier: GPL-3.0-or-later
import { queryOptions } from '@tanstack/react-query';
import type { AnilistId } from '../../api/bindings/AnilistId';
import { commands } from '../../api/commands';

export const entryQuery = (show: AnilistId) =>
  queryOptions({ queryKey: ['library_entry', show], queryFn: () => commands.library_entry(show) });

export const collectionsQuery = queryOptions({
  queryKey: ['library_collections'],
  queryFn: () => commands.library_collections(),
});
