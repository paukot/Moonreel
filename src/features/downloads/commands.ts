// SPDX-License-Identifier: GPL-3.0-or-later
// What the page asks of the queue. A failure is a toast: the row it was pressed on stays as it was.
import { useQueryClient, type QueryClient } from '@tanstack/react-query';
import type { DownloadCommand } from '../../api/bindings/DownloadCommand';
import type { DownloadList } from '../../api/bindings/DownloadList';
import type { DownloadTarget } from '../../api/bindings/DownloadTarget';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { showToast } from '../../components/ui/toasts';
import { downloadsQuery } from './queries';

export function toastFailure(error: unknown) {
  const { title, body } = errorText(toIpcError(error));
  showToast({ level: 'danger', title, message: body });
}

export function sendQueueCommand(client: QueryClient, target: DownloadTarget, command: DownloadCommand) {
  return commands.downloads_command(target, command).then((list: DownloadList) => {
    client.setQueryData(downloadsQuery.queryKey, list);
  }, toastFailure);
}

export function useQueueCommand() {
  const client = useQueryClient();
  return (target: DownloadTarget, command: DownloadCommand) => void sendQueueCommand(client, target, command);
}
