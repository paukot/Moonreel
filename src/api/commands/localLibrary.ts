// SPDX-License-Identifier: GPL-3.0-or-later
import type { AnilistId } from '../bindings/AnilistId';
import type { LibraryRoot } from '../bindings/LibraryRoot';
import type { LocalGroup } from '../bindings/LocalGroup';
import type { LocalMediaFile } from '../bindings/LocalMediaFile';
import type { LocalShow } from '../bindings/LocalShow';
import type { LocalShowSummary } from '../bindings/LocalShowSummary';
import type { ScanSummary } from '../bindings/ScanSummary';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const localLibraryCommands = {
  local_roots_list: () => invoke<LibraryRoot[]>('local_roots_list'),
  local_root_add: () => invoke<LibraryRoot | null>('local_root_add'),
  local_root_remove: (rootId: number) => invoke<null>('local_root_remove', { rootId }),
  local_root_set_enabled: (rootId: number, enabled: boolean) =>
    invoke<null>('local_root_set_enabled', { rootId, enabled }),
  local_scan: () => invoke<ScanSummary | null>('local_scan'),
  local_unmatched_list: () => invoke<LocalGroup[]>('local_unmatched_list'),
  local_group_match: (groupId: number, anilistId: AnilistId | null) =>
    invoke<null>('local_group_match', { groupId, anilistId }),
  local_show_files: (anilistId: AnilistId) => invoke<LocalMediaFile[]>('local_show_files', { anilistId }),
  local_show_groups: (anilistId: AnilistId) => invoke<LocalGroup[]>('local_show_groups', { anilistId }),
  local_purge_missing: () => invoke<number>('local_purge_missing'),
  local_group_files: (groupId: number) => invoke<LocalMediaFile[]>('local_group_files', { groupId }),
  local_availability: () => invoke<LocalShowSummary[]>('local_availability'),
  /** The shows of My Library, with what they are filtered by. */
  local_shows: () => invoke<LocalShow[]>('local_shows'),
  local_reveal_file: (fileId: number) => invoke<null>('local_reveal_file', { fileId }),
} satisfies Partial<Record<CommandName, unknown>>;
