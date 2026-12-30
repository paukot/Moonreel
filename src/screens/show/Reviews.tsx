// SPDX-License-Identifier: GPL-3.0-or-later
import { ExternalLink } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { ReviewEntry } from '../../api/bindings/ReviewEntry';
import { openPage } from '../../app/openPage';
import { Facts } from '../../components/Facts';

/** The heads of the reviews that were found most helpful. Each opens on AniList. */
export function Reviews({ reviews }: { reviews: readonly ReviewEntry[] }) {
  const { t } = useTranslation('show');
  return (
    <ul aria-label={t('reviews.title')} className="grid grid-cols-1 gap-4 @sm:grid-cols-2 @lg:grid-cols-3">
      {reviews.map((review) => (
        <li key={review.id} className="flex">
          <button
            type="button"
            onClick={() => openPage(`https://anilist.co/review/${review.id}`)}
            className="flex w-full flex-col items-start gap-3 rounded-md bg-surface-2 p-4 text-start text-text hover:bg-surface-3"
          >
            {/* Written by whoever wrote the review, in English. */}
            <span lang="en" className="text-body-lg wrap-anywhere">
              {review.summary}
            </span>
            <span className="mt-auto flex w-full items-end justify-between gap-3">
              <span className="flex min-w-0 flex-wrap text-caption text-text-secondary *:max-w-full *:truncate">
                <Facts
                  facts={[
                    t('reviews.by', { author: review.author }),
                    ...(review.score === null ? [] : [t('reviews.score', { score: review.score })]),
                    ...(review.votes > 0 ? [t('reviews.helpful', { rating: review.rating, count: review.votes })] : []),
                  ]}
                />
              </span>
              <ExternalLink className="size-4 shrink-0 text-text-muted" />
              <span className="sr-only">{t('open_anilist')}</span>
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
