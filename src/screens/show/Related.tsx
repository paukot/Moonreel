// SPDX-License-Identifier: GPL-3.0-or-later
import { HardDrive } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { Relation } from '../../api/bindings/Relation';
import type { TitleLanguage } from '../../api/bindings/TitleLanguage';
import { Badge } from '../../components/ui/Badge';
import { useLocalAvailabilityMap } from '../../features/local/queries';
import { showTitle, titleLang } from '../../features/show/facts';
import { showPath } from '../../features/show/show';

// Named in full, so that the check of the translation files finds them.
const RELATIONS = {
  PREQUEL: 'relation.prequel',
  SEQUEL: 'relation.sequel',
  SIDE_STORY: 'relation.side_story',
  PARENT: 'relation.parent',
  SPIN_OFF: 'relation.spin_off',
  ALTERNATIVE: 'relation.alternative',
  SUMMARY: 'relation.summary',
  CHARACTER: 'relation.character',
  COMPILATION: 'relation.compilation',
  CONTAINS: 'relation.contains',
  OTHER: 'relation.other',
} as const;

/** The shows beside this one, each with what it is to it. */
export function Related({ relations, language }: { relations: Relation[]; language: TitleLanguage }) {
  const { t } = useTranslation(['show', 'local']);
  const localMap = useLocalAvailabilityMap();

  return (
    <section aria-labelledby="related" className="flex flex-col gap-2">
      <h2 id="related" className="text-title">
        {t('related')}
      </h2>
      <ul className="flex flex-wrap gap-2">
        {relations.map((related) => {
          const title = showTitle({ ...related, title_native: null }, language) ?? t('untitled');
          const avail = localMap.get(related.anilist_id)?.availability;
          return (
            <li key={related.anilist_id}>
              <Link
                to={showPath({ anilist: related.anilist_id })}
                className="flex min-h-12 max-w-80 flex-col gap-1 rounded-lg bg-surface-2 px-3 py-2 wrap-anywhere text-text hover:bg-surface-3"
              >
                <span lang={titleLang(title)} className="text-label">
                  {title}
                </span>
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-caption text-text-muted">
                    {t(RELATIONS[related.relation as keyof typeof RELATIONS] ?? RELATIONS.OTHER)}
                  </span>
                  {avail?.has_files && (
                    <Badge icon={<HardDrive />}>
                      {avail.movie_count > 0 && avail.episode_count === 0
                        ? t('local:badge.movie')
                        : avail.episode_count > 0
                          ? t('local:badge.episodes', { count: avail.episode_count })
                          : t('local:badge.on_disk')}
                    </Badge>
                  )}
                </div>
              </Link>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
