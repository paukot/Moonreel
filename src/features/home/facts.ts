// SPDX-License-Identifier: GPL-3.0-or-later
// What a card of Home says about a show of a list.
import { useTranslation } from 'react-i18next';
import type { Airing } from '../../api/bindings/Airing';
import type { NextEpisode } from '../../api/bindings/NextEpisode';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import { timeUntil } from '../time';

const passed = (at: number) => at * 1000 <= Date.now();

/** The airing while it is still to come: what the host saw ahead may be behind by now. */
export const ahead = (airing: Airing | null) => (airing && !passed(airing.at) ? airing : undefined);

/** The next airing, while AniList has named one. */
export function airing(info: ShowInfo | null) {
  const { next_airing_episode: episode, next_airing_at: at } = info ?? {};
  return episode && at ? { episode, at } : undefined;
}

/** Of an episode that was started and not finished. */
export const minutesLeft = (next: NextEpisode | null) =>
  next && next.position > 0 && next.duration ? Math.max(1, Math.ceil((next.duration - next.position) / 60)) : undefined;

export function useListFacts() {
  const { t, i18n } = useTranslation(['home', 'show']);
  const airs = ({ episode, at }: Airing) =>
    passed(at) ? t('aired', { episode }) : t('airs', { episode, when: timeUntil(at) });
  return {
    /** "Ep 3 in 2 days" or "Ep 3 aired". */
    season(info: ShowInfo) {
      const next = airing(info);
      return next && airs(next);
    },
    airs,
    /** "Episode 6 in 3 days", of one that a show waits for. */
    waits: ({ episode, at }: Airing) => t('waits', { episode, when: timeUntil(at) }),
    /** "Episode 7" or "Episode 7, new". */
    next: ({ episode, new: fresh }: NextEpisode) => (fresh ? t('new_episode', { episode }) : t('episode', { episode })),
    trending(info: ShowInfo) {
      if (info.score === null) return undefined;
      const score = new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 1 }).format(info.score / 10);
      return t('show:score', { score });
    },
  };
}
