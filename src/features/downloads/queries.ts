// SPDX-License-Identifier: GPL-3.0-or-later
// The queue and the downloaded files. `useDownloadsMirror` keeps both current.
import { queryOptions } from '@tanstack/react-query';
import { commands } from '../../api/commands';
import type { AnilistId } from '../../api/bindings/AnilistId';

export const downloadsQuery = queryOptions({ queryKey: ['downloads_list'], queryFn: commands.downloads_list });

/** The files of one show, or of all of them. */
export const downloadedFilesQuery = (anilistId?: AnilistId) =>
  queryOptions({
    queryKey: ['downloads_files', anilistId ?? 'all'],
    queryFn: () => commands.downloads_files(anilistId),
  });
