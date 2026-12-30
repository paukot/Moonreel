// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import { showToast } from '../../components/ui/toasts';
import { useAddLibraryRoot, useScanLocalLibrary } from './queries';

/** Chooses a folder of the library, which is scanned next. The end of a scan is told by a toast. */
export function useAddFolder() {
  const { t } = useTranslation('local');
  const scan = useScanLocalLibrary();
  const root = useAddLibraryRoot();
  const start = () =>
    scan.mutate(undefined, {
      onSuccess: (summary) => {
        // Another scan runs, which the page shows already.
        if (!summary) return;
        showToast({
          level: 'success',
          message: t('scan_done', {
            files: summary.files_found,
            groups: summary.groups_total,
            matched: summary.groups_matched,
          }),
        });
      },
    });
  return {
    add: () => root.mutate(undefined, { onSuccess: (added) => void (added && start()) }),
    adding: root.isPending,
    scan: start,
    scanning: scan.isPending,
  };
}
