// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import type { LocalAvailability } from '../../api/bindings/LocalAvailability';

/** "12 episodes on disk", for a show that has files on this computer. */
export function useDiskCount() {
  const { t } = useTranslation('local');
  return (avail: LocalAvailability | null | undefined) => {
    if (!avail?.has_files) return undefined;
    return avail.episode_count > 0 ? t('episodes_on_disk', { count: avail.episode_count }) : t('badge.on_disk');
  };
}
