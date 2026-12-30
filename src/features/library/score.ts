// SPDX-License-Identifier: GPL-3.0-or-later
// A score is kept out of 100 and written the way the user's account writes it (docs/08,
// Scores).
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { ScoreFormat } from '../../api/bindings/ScoreFormat';
import type { TrackerAccount } from '../../api/bindings/TrackerAccount';
import type { TrackerKind } from '../../api/bindings/TrackerKind';
import { useSettings } from '../../app/queries';
import { trackerAccountsQuery } from '../trackers/queries';

/** `half_steps` is out of 10 without an account, which would know nothing between. */
export type Scale = ScoreFormat | 'half_steps';

/** What a slider moves by, out of 100. */
export const STEPS = { hundred: 1, ten_decimal: 1, ten: 10, half_steps: 5 } as const;

/** What AniList keeps for one star to five, and for a face. */
export const STARS = [10, 30, 50, 70, 90] as const;
export const FACES = [35, 60, 85] as const;

/** Which of the choices a score is next to, counted from 0. */
export function nearest(score: number, choices: readonly number[]): number {
  const away = choices.map((one) => Math.abs(one - score));
  return away.lastIndexOf(Math.min(...away));
}

// Named in full, so that the check of the translation files finds them.
export const FACE_NAMES = ['library:score.face_bad', 'library:score.face_fine', 'library:score.face_good'] as const;

/** The account whose way of writing scores is used: the chosen one, or the only one. */
export const primaryOf = (accounts: readonly TrackerAccount[], chosen: TrackerKind | undefined) =>
  accounts.find(({ tracker }) => tracker === chosen) ?? accounts[0];

/** Only for pages: what the app starts with asks for no account. */
export function useScale(): Scale {
  const accounts = useQuery(trackerAccountsQuery).data ?? [];
  const chosen = useSettings().data?.['trackers.primary'];
  return primaryOf(accounts, chosen)?.score_format ?? 'half_steps';
}

/** A score in words, as short as a column needs it and in full. */
export function useScoreText(scale: Scale) {
  const { t, i18n } = useTranslation(['library', 'common']);
  return (score: number): { short: string; full: string } => {
    if (scale === 'faces') {
      const face = t(FACE_NAMES[nearest(score, FACES)] ?? FACE_NAMES[0]);
      return { short: face, full: face };
    }
    const most = scale === 'stars' ? 5 : scale === 'hundred' ? 100 : 10;
    const value =
      scale === 'stars'
        ? nearest(score, STARS) + 1
        : scale === 'hundred'
          ? score
          : scale === 'ten'
            ? Math.round(score / 10)
            : score / 10;
    const written = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 }).format(value);
    return {
      short: scale === 'stars' ? t('score.of', { score: written, most }) : written,
      full: scale === 'stars' ? t('score.stars', { count: value }) : t('score.value', { score: written, most }),
    };
  };
}
