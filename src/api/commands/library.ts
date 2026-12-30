// SPDX-License-Identifier: GPL-3.0-or-later
import type { AnilistId } from '../bindings/AnilistId';
import type { Collection } from '../bindings/Collection';
import type { EditedEntry } from '../bindings/EditedEntry';
import type { EpisodeNumber } from '../bindings/EpisodeNumber';
import type { ImportSummary } from '../bindings/ImportSummary';
import type { LibraryExport } from '../bindings/LibraryExport';
import type { LibraryFilter } from '../bindings/LibraryFilter';
import type { LibraryList } from '../bindings/LibraryList';
import type { LibraryPatch } from '../bindings/LibraryPatch';
import type { LibraryStatus } from '../bindings/LibraryStatus';
import type { RemoveOptions } from '../bindings/RemoveOptions';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const libraryCommands = {
  /** One list or collection, the show added last first, and the size of every list. */
  library_list: (filter: LibraryFilter) => invoke<LibraryList>('library_list', { filter }),
  /** Puts a show on a list or on another one, and changes what is kept of it there. */
  library_set_entry: (anilistId: AnilistId, patch: LibraryPatch) =>
    invoke<null>('library_set_entry', { anilistId, patch }),
  /** What is kept of a show, with what it is a show of, whether or not it is on a list. */
  library_entry: (anilistId: AnilistId) => invoke<EditedEntry>('library_entry', { anilistId }),
  library_collections: () => invoke<Collection[]>('library_collections'),
  library_add_collection: (name: string) => invoke<null>('library_add_collection', { name }),
  /** The shows stay on their lists. One that is a custom list on AniList goes there too. */
  library_delete_collection: (name: string) => invoke<null>('library_delete_collection', { name }),
  library_remove: (anilistId: AnilistId, options: RemoveOptions) =>
    invoke<null>('library_remove', { anilistId, options }),
  /** The same for many shows at once, which only change their list. */
  library_set_statuses: (anilistIds: AnilistId[], status: LibraryStatus) =>
    invoke<null>('library_set_statuses', { anilistIds, status }),
  /** Takes many shows off the lists. What was watched stays, and so do entries on trackers. */
  library_remove_many: (anilistIds: AnilistId[]) => invoke<null>('library_remove_many', { anilistIds }),
  /** Marks one episode or many as watched, or takes the marks away. */
  progress_set: (anilistId: AnilistId, episodes: EpisodeNumber[], watched: boolean) =>
    invoke<null>('progress_set', { anilistId, episodes, watched }),
  /** Writes the library into a file the user chooses. Null when they choose none. */
  library_export: () => invoke<LibraryExport | null>('library_export'),
  /** Merges a file the user chooses into the library. Null when they choose none. */
  library_import: () => invoke<ImportSummary | null>('library_import'),
} satisfies Partial<Record<CommandName, unknown>>;
