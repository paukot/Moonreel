// SPDX-License-Identifier: GPL-3.0-or-later
// "More like this" (AniList Recommendations) and Related franchise cards for the Watch sidebar.
import { HardDrive, Star } from 'lucide-react';
import { memo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { Recommendation } from '../../api/bindings/Recommendation';
import type { Relation } from '../../api/bindings/Relation';
import { anilistPicture, coverOf, type PictureSource } from '../../api/images';
import { Picture } from '../../components/Picture';
import { Badge } from '../../components/ui/Badge';
import { useLocalAvailabilityMap } from '../../features/local/queries';

function Thumb({ anilistId, assetUrl, color }: { anilistId: number; assetUrl?: string | null; color?: string | null }) {
  const [failed, setFailed] = useState(false);
  let image: PictureSource | undefined;
  if (!failed) {
    image = anilistPicture(assetUrl);
    if (!image) {
      try {
        image = coverOf(anilistId);
      } catch {
        image = undefined;
      }
    }
  }
  return (
    <span
      aria-hidden="true"
      className="block h-16 w-11 shrink-0 overflow-hidden rounded-md bg-surface-3 2xl:h-20 2xl:w-14"
      style={color ? { backgroundColor: color } : undefined}
    >
      {image && (
        <Picture
          image={image}
          width={{ base: 11, '2xl': 14 }}
          lazy
          className="size-full"
          onFail={() => setFailed(true)}
        />
      )}
    </span>
  );
}

export const WatchRecommendations = memo(function WatchRecommendations({
  recommendations,
  relations,
}: {
  recommendations: readonly Recommendation[];
  relations: readonly Relation[];
}) {
  const { t } = useTranslation(['player', 'local', 'show']);
  const localMap = useLocalAvailabilityMap();

  return (
    <>
      {recommendations.length > 0 && (
        <section className="flex flex-col gap-2 rounded-xl border border-border/70 bg-surface-2 p-4">
          <h2 className="text-heading">{t('overlay.more_like_this')}</h2>
          <ul className="flex flex-col gap-2">
            {recommendations.slice(0, 8).map((rec) => {
              const avail = localMap.get(rec.anilist_id)?.availability;
              return (
                <li key={rec.anilist_id}>
                  <Link
                    to={`/show/${rec.anilist_id}`}
                    className="flex items-center gap-3 rounded-xl p-1.5 transition-colors hover:bg-surface-3"
                  >
                    <Thumb anilistId={rec.anilist_id} assetUrl={rec.cover_url} color={rec.cover_color} />
                    <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                      <p className="line-clamp-2 text-body font-medium text-text">
                        {rec.title_english ?? rec.title_romaji}
                      </p>
                      <div className="flex flex-wrap items-center gap-2 text-caption text-text-muted">
                        {rec.format && <span>{rec.format}</span>}
                        {rec.episodes_total != null && (
                          <span>{t('show:episode_count_short', { count: rec.episodes_total })}</span>
                        )}
                        {rec.score != null && (
                          <span className="inline-flex items-center gap-0.5 text-accent">
                            <Star className="size-3" aria-hidden="true" />
                            {t('show:meta.score_percent', { score: rec.score })}
                          </span>
                        )}
                      </div>
                      {avail?.has_files && (
                        <div className="pt-0.5">
                          <Badge icon={<HardDrive />} tone="accent">
                            {avail.movie_count > 0 && avail.episode_count === 0
                              ? t('local:badge.on_disk_movie')
                              : avail.episode_count > 0
                                ? t('local:badge.on_disk_episodes', { count: avail.episode_count })
                                : t('local:badge.on_disk')}
                          </Badge>
                        </div>
                      )}
                    </div>
                  </Link>
                </li>
              );
            })}
          </ul>
        </section>
      )}

      {relations.length > 0 && (
        <section className="flex flex-col gap-2 rounded-xl border border-border/70 bg-surface-2 p-4">
          <h2 className="text-heading">{t('overlay.related')}</h2>
          <ul className="flex flex-col gap-2">
            {relations.slice(0, 6).map((rel) => {
              const avail = localMap.get(rel.anilist_id)?.availability;
              return (
                <li key={rel.anilist_id}>
                  <Link
                    to={`/show/${rel.anilist_id}`}
                    className="flex items-center gap-3 rounded-xl p-1.5 transition-colors hover:bg-surface-3"
                  >
                    <Thumb anilistId={rel.anilist_id} />
                    <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                      <p className="truncate text-body font-medium text-text">
                        {rel.title_english ?? rel.title_romaji}
                      </p>
                      <p className="text-caption text-text-muted">{rel.relation}</p>
                      {avail?.has_files && (
                        <div className="pt-0.5">
                          <Badge icon={<HardDrive />} tone="accent">
                            {t('local:badge.on_disk')}
                          </Badge>
                        </div>
                      )}
                    </div>
                  </Link>
                </li>
              );
            })}
          </ul>
        </section>
      )}
    </>
  );
});
