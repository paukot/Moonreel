// SPDX-License-Identifier: GPL-3.0-or-later
import { queryOptions, useMutation, useQueryClient } from '@tanstack/react-query';
import type { EnginePacks } from '../../api/bindings/EnginePacks';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { errorText } from '../../app/errorText';
import { showToast } from '../../components/ui/toasts';

/** Read again when `moonreel://engine/packs` says so. */
export const enginePacksQuery = queryOptions({ queryKey: ['engine_packs'], queryFn: commands.engine_packs });

export function toastError(error: unknown) {
  const { title, body } = errorText(toIpcError(error));
  showToast({ level: 'danger', title, message: body });
}

/** A command that changes the packs, and answers what they are after it. */
export function usePackChange<T = void>(
  change: (wanted: T) => Promise<EnginePacks>,
  {
    onDone,
    onError = toastError,
  }: { onDone?: (packs: EnginePacks, wanted: T) => void; onError?: (error: unknown) => void } = {},
) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: change,
    onSuccess: (packs, wanted) => {
      client.setQueryData(enginePacksQuery.queryKey, packs);
      onDone?.(packs, wanted);
    },
    onError,
  });
}
