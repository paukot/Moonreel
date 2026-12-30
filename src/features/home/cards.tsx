// SPDX-License-Identifier: GPL-3.0-or-later
import { HardDrive } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { LocalAvailability } from '../../api/bindings/LocalAvailability';

/** The mark of a show that has files on this computer. */
export function useDiskBadge() {
  const { t } = useTranslation('local');
  return (avail: LocalAvailability | null | undefined, emphasized = false) => {
    if (!avail?.has_files) return undefined;
    const film = avail.movie_count > 0 && avail.episode_count === 0;
    const count = avail.episode_count;
    const label = emphasized
      ? film
        ? t('badge.on_disk_movie')
        : count > 0
          ? t('badge.on_disk_episodes', { count })
          : t('badge.on_disk')
      : film
        ? t('badge.movie')
        : count > 0
          ? t('badge.episodes', { count })
          : t('badge.on_disk');
    return { icon: <HardDrive />, tone: emphasized ? ('accent' as const) : ('default' as const), label };
  };
}
