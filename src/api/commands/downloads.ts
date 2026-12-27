// SPDX-License-Identifier: GPL-3.0-or-later
import type { AnilistId } from '../bindings/AnilistId';
import type { DownloadCommand } from '../bindings/DownloadCommand';
import type { DownloadedFile } from '../bindings/DownloadedFile';
import type { DownloadEstimate } from '../bindings/DownloadEstimate';
import type { DownloadItem } from '../bindings/DownloadItem';
import type { DownloadList } from '../bindings/DownloadList';
import type { DownloadTarget } from '../bindings/DownloadTarget';
import type { Enqueued } from '../bindings/Enqueued';
import type { Rescan } from '../bindings/Rescan';
import type { CommandName } from '../commands.generated';
import { invoke } from '../ipc';

export const downloadsCommands = {
  /** Refuses each episode that is there already, and takes the others. */
  downloads_enqueue: (items: DownloadItem[]) => invoke<Enqueued>('downloads_enqueue', { items }),
  downloads_list: () => invoke<DownloadList>('downloads_list'),
  /** One that means nothing in the state of a job does nothing. Resolves with the list as it is then. */
  downloads_command: (target: DownloadTarget, command: DownloadCommand) =>
    invoke<DownloadList>('downloads_command', { target, command }),
  /** Unknown IDs mean nothing, and jobs that are not named go to the end. */
  downloads_reorder: (ids: number[]) => invoke<DownloadList>('downloads_reorder', { ids }),
  /** About how much room these episodes take, before they are added. */
  downloads_estimate: (items: DownloadItem[]) => invoke<DownloadEstimate>('downloads_estimate', { items }),
  /** Those of every show without an ID. */
  downloads_files: (anilist_id?: AnilistId) => invoke<DownloadedFile[]>('downloads_files', { anilistId: anilist_id }),
  /**
   * Not `permanently`, it goes to the trash or fails with `downloads.trash_unavailable`. One that is
   * missing is only forgotten.
   */
  downloads_delete_file: (id: number, permanently: boolean) =>
    invoke<null>('downloads_delete_file', { id, permanently }),
  /** False when the file is back: it stays listed, and no file is touched. */
  downloads_forget_file: (id: number) => invoke<boolean>('downloads_forget_file', { id }),
  downloads_reveal_file: (id: number) => invoke<null>('downloads_reveal_file', { id }),
  downloads_rescan: () => invoke<Rescan>('downloads_rescan'),
  /** Forgets the files that are gone, and resolves with their number. */
  downloads_clean_missing: () => invoke<number>('downloads_clean_missing'),
  /** What a file would be called. Fails with `app.setting_invalid`. */
  downloads_template_example: (template: string) => invoke<string>('downloads_template_example', { template }),
} satisfies Partial<Record<CommandName, unknown>>;
