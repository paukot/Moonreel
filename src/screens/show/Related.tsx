// SPDX-License-Identifier: GPL-3.0-or-later
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { Relation } from '../../api/bindings/Relation';
import type { TitleLanguage } from '../../api/bindings/TitleLanguage';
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
  const { t } = useTranslation('show');

  return (
    <section aria-labelledby="related" className="flex flex-col gap-2">
      <h2 id="related" className="text-title">
        {t('related')}
      </h2>
      <ul className="flex flex-wrap gap-2">
        {relations.map((related) => {
          const title = showTitle({ ...related, title_native: null }, language) ?? t('untitled');
          return (
            <li key={related.anilist_id}>
              <Link
                to={showPath({ anilist: related.anilist_id })}
                className="flex min-h-12 max-w-80 flex-col rounded-md bg-surface-2 px-3 py-2 wrap-anywhere text-text hover:bg-surface-3"
              >
                <span lang={titleLang(title)} className="text-label">
                  {title}
                </span>
                <span className="text-caption text-text-muted">
                  {t(RELATIONS[related.relation as keyof typeof RELATIONS] ?? RELATIONS.OTHER)}
                </span>
              </Link>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
