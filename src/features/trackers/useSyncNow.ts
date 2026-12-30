// SPDX-License-Identifier: GPL-3.0-or-later
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { TrackerKind } from '../../api/bindings/TrackerKind';
import { commands } from '../../api/commands';
import { toIpcError } from '../../api/ipc';
import { toastError } from '../../app/bannerStore';
import { showToast } from '../../components/ui/toasts';
import { TRACKERS } from './queries';

/** Syncs the whole list with one tracker. */
export function useSyncNow(tracker: TrackerKind, service: string) {
  const { t } = useTranslation('settings');
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => commands.trackers_sync_now(tracker),
    onSuccess: (report) => {
      void client.invalidateQueries({ queryKey: TRACKERS });
      showToast({
        level: 'success',
        message: t('trackers.synced_toast', {
          service,
          pulled: report.pulled,
          pushed: report.pushed,
          merged: report.merged,
        }),
      });
      if (report.unmatched > 0) {
        showToast({
          level: 'warning',
          message: t('trackers.unmatched_toast', { service, count: report.unmatched }),
        });
      }
    },
    // Why a sync did not reach its end stands beside the account.
    onError: (error) => {
      if (!toIpcError(error).code.startsWith('tracker.')) toastError(error);
    },
  });
}
