// SPDX-License-Identifier: GPL-3.0-or-later
// The cards of the shows in the lists: what each says below its poster, and what opening it does.
import { HardDrive } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { LocalAvailability } from '../../api/bindings/LocalAvailability';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import { coverOf } from '../../api/images';
import { PosterCard } from '../../components/PosterCard';
import { useLocalAvailabilityMap } from '../local/queries';
import { titleLang } from '../show/facts';
import { useNaming } from '../show/named';
import { showPath } from '../show/show';

const poster = (id: AnilistId, info: ShowInfo | null) => (info?.poster ? coverOf(id) : undefined);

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

/** A show of a list, which opens its page. */
export function ShowItem({
  id,
  info,
  stored = '',
  facts,
  emphasizeOnDisk = false,
}: {
  id: AnilistId;
  info: ShowInfo | null;
  stored?: string;
  facts?: string;
  /** Shows an explicit "On disk" accent badge when the show is in the user's local library. */
  emphasizeOnDisk?: boolean;
}) {
  const navigate = useNavigate();
  const title = useNaming()(info, stored);
  const localMap = useLocalAvailabilityMap();
  const badge = useDiskBadge()(localMap.get(id)?.availability, emphasizeOnDisk);

  return (
    <PosterCard
      title={title}
      lang={titleLang(title)}
      facts={facts}
      image={poster(id, info)}
      color={info?.cover_color ?? undefined}
      badge={badge}
      onClick={() => void navigate(showPath({ anilist: id }))}
    />
  );
}
