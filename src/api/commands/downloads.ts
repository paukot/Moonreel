// SPDX-License-Identifier: GPL-3.0-or-later
import type { DownloadCommand } from '../bindings/DownloadCommand';
import type { DownloadItem } from '../bindings/DownloadItem';
import type { DownloadList } from '../bindings/DownloadList';
import type { DownloadTarget } from '../bindings/DownloadTarget';
import type { Enqueued } from '../bindings/Enqueued';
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
} satisfies Partial<Record<CommandName, unknown>>;
