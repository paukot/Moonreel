// SPDX-License-Identifier: GPL-3.0-or-later
import { HardDrive } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { Relation } from '../../api/bindings/Relation';
import type { TitleLanguage } from '../../api/bindings/TitleLanguage';
import { coverOf, type PictureSource } from '../../api/images';
import { Picture } from '../../components/Picture';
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

const FORMATS = {
  TV: 'format.tv',
  MOVIE: 'format.movie',
  OVA: 'format.ova',
  ONA: 'format.ona',
  SPECIAL: 'format.special',
  TV_SHORT: 'format.tv_short',
} as const;

function RelationCover({ anilistId }: { anilistId: number }) {
  const [failed, setFailed] = useState(false);
  let image: PictureSource | null = null;
  if (!failed) {
    try {
      image = coverOf(anilistId);
    } catch {
      image = null;
    }
  }
  return (
    <span aria-hidden="true" className="block h-24 w-16 shrink-0 overflow-hidden bg-surface-3 2xl:h-28 2xl:w-20">
      {image && (
        <Picture
          image={image}
          width={{ base: 16, '2xl': 20 }}
          lazy
          className="size-full"
          onFail={() => setFailed(true)}
        />
      )}
    </span>
  );
}

/** The shows beside this one, each with cover art and what it is to it (AniList Relations grid). */
export function Related({ relations, language }: { relations: Relation[]; language: TitleLanguage }) {
  const { t } = useTranslation(['show', 'local']);
  const localMap = useLocalAvailabilityMap();

  return (
    <section aria-labelledby="related" className="flex flex-col gap-3">
      <h2 id="related" className="text-title">
        {t('related')}
      </h2>
      <ul className="grid grid-cols-1 gap-3 sm:grid-cols-2 2xl:grid-cols-3">
        {relations.map((related) => {
          const title = showTitle({ ...related, title_native: null }, language) ?? t('untitled');
          const avail = localMap.get(related.anilist_id)?.availability;
          const formatKey = related.format ? FORMATS[related.format as keyof typeof FORMATS] : undefined;
          return (
            <li key={related.anilist_id}>
              <Link
                to={showPath({ anilist: related.anilist_id })}
                className="flex h-full overflow-hidden rounded-lg bg-surface-2 text-text transition-colors hover:bg-surface-3"
              >
                <RelationCover anilistId={related.anilist_id} />
                <span className="flex min-w-0 flex-1 flex-col justify-between gap-1 p-3 wrap-anywhere">
                  <span className="flex flex-col gap-0.5">
                    <span className="text-caption font-medium text-accent">
                      {t(RELATIONS[related.relation as keyof typeof RELATIONS] ?? RELATIONS.OTHER)}
                    </span>
                    <span lang={titleLang(title)} className="line-clamp-2 text-label">
                      {title}
                    </span>
                  </span>
                  <span className="flex flex-wrap items-center gap-2">
                    {formatKey && <span className="text-caption text-text-muted">{t(formatKey)}</span>}
                    {avail?.has_files && (
                      <Badge icon={<HardDrive />} tone="accent">
                        {avail.movie_count > 0 && avail.episode_count === 0
                          ? t('local:badge.on_disk_movie')
                          : avail.episode_count > 0
                            ? t('local:badge.on_disk_episodes', { count: avail.episode_count })
                            : t('local:badge.on_disk')}
                      </Badge>
                    )}
                  </span>
                </span>
              </Link>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
