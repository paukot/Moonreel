// SPDX-License-Identifier: GPL-3.0-or-later
// What a card of Home says about a show of a list.
import { useTranslation } from 'react-i18next';
import type { Airing } from '../../api/bindings/Airing';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import { timeUntil } from '../time';

const passed = (at: number) => at * 1000 <= Date.now();

/** The airing while it is still to come: what the host saw ahead may be behind by now. */
export const ahead = (airing: Airing | null) => (airing && !passed(airing.at) ? airing : undefined);

/** The next airing, while AniList has named one. */
export function airing(info: ShowInfo | null) {
  const { next_airing_episode: episode, next_airing_at: at } = info ?? {};
  return episode && at ? { episode, at, past: passed(at) } : undefined;
}

export function useListFacts() {
  const { t, i18n } = useTranslation(['home', 'show']);
  return {
    /** "Ep 3 in 2 days" or "Ep 3 aired". */
    season(info: ShowInfo) {
      const next = airing(info);
      if (!next) return undefined;
      return next.past
        ? t('aired', { episode: next.episode })
        : t('airs', { episode: next.episode, when: timeUntil(next.at) });
    },
    trending(info: ShowInfo) {
      if (info.score === null) return undefined;
      const score = new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 1 }).format(info.score / 10);
      return t('show:score', { score });
    },
  };
}
