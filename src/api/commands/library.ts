// SPDX-License-Identifier: GPL-3.0-or-later
import type { AnilistId } from '../bindings/AnilistId';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { LibraryFilter } from '../bindings/LibraryFilter';
import type { LibraryList } from '../bindings/LibraryList';
import type { LibraryPatch } from '../bindings/LibraryPatch';
import type { RemoveOptions } from '../bindings/RemoveOptions';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const libraryCommands = {
  /** One list, the show added last first, and the size of every list. */
  library_list: (filter: LibraryFilter) => invoke<LibraryList>('library_list', { filter }),
  /** Puts a show on a list or on another one, and changes what is kept of it there. */
  library_set_entry: (anilistId: AnilistId, patch: LibraryPatch) =>
    invoke<null>('library_set_entry', { anilistId, patch }),
  library_remove: (anilistId: AnilistId, options: RemoveOptions) =>
    invoke<null>('library_remove', { anilistId, options }),
  /** Marks one episode or many as watched, or takes the marks away. */
  progress_set: (anilistId: AnilistId, episodes: EpisodeNumber[], watched: boolean) =>
    invoke<null>('progress_set', { anilistId, episodes, watched }),
} satisfies Partial<Record<CommandName, unknown>>;
