// SPDX-License-Identifier: GPL-3.0-or-later
// "More like this" (AniList Recommendations) and Related franchise cards for the Watch sidebar.
import { memo, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { Recommendation } from '../../api/bindings/Recommendation';
import type { Relation } from '../../api/bindings/Relation';
import { anilistPicture, coverOf, type PictureSource } from '../../api/images';
import { useSettings } from '../../app/queries';
import { Facts } from '../../components/Facts';
import { Picture } from '../../components/Picture';
import { Badge } from '../../components/ui/Badge';
import { useDiskBadge } from '../../features/home/cards';
import { useLocalAvailabilityMap } from '../../features/local/queries';
import { FORMATS, showTitle, titleLang } from '../../features/show/facts';
import { RELATIONS } from '../../features/show/relations';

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
      className="block h-16 w-11 shrink-0 overflow-hidden rounded-md bg-surface-3 @lg:h-20 @lg:w-14"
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

/** A show that leads to its page. */
function ShowLink({
  id,
  title,
  facts,
  assetUrl,
  color,
}: {
  id: AnilistId;
  title: string;
  facts: readonly (string | false | undefined)[];
  assetUrl?: string | null;
  color?: string | null;
}) {
  const onDisk = useDiskBadge()(useLocalAvailabilityMap().get(id)?.availability, true);
  return (
    <li>
      <Link
        to={`/show/${id}`}
        className="flex items-center gap-3 rounded-xl p-1.5 transition-colors duration-(--duration-fast) hover:bg-surface-3"
      >
        <Thumb anilistId={id} assetUrl={assetUrl} color={color} />
        <span className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span lang={titleLang(title)} className="line-clamp-2 text-body font-medium text-text">
            {title}
          </span>
          <span className="text-caption text-text-muted">
            <Facts facts={facts.filter((fact): fact is string => !!fact)} />
          </span>
          {onDisk && (
            <span className="flex pt-0.5">
              <Badge icon={onDisk.icon} tone={onDisk.tone}>
                {onDisk.label}
              </Badge>
            </span>
          )}
        </span>
      </Link>
    </li>
  );
}

function Shows({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2 rounded-xl border border-border/70 bg-surface-2 p-4">
      <h2 className="text-heading">{title}</h2>
      <ul className="flex flex-col gap-2">{children}</ul>
    </section>
  );
}

export const WatchRecommendations = memo(function WatchRecommendations({
  recommendations,
  relations,
}: {
  recommendations: readonly Recommendation[];
  relations: readonly Relation[];
}) {
  const { t, i18n } = useTranslation(['player', 'show']);
  const language = useSettings().data?.['ui.title_language'] ?? 'english';
  const score = new Intl.NumberFormat(i18n.language, { minimumFractionDigits: 1 });
  const titled = (show: Recommendation | Relation) =>
    showTitle({ ...show, title_native: null }, language) ?? t('show:untitled');
  const formatOf = ({ format }: Recommendation | Relation) => {
    const known = FORMATS[format as keyof typeof FORMATS];
    return known && t(known);
  };

  return (
    <>
      {recommendations.length > 0 && (
        <Shows title={t('overlay.more_like_this')}>
          {recommendations.slice(0, 8).map((show) => (
            <ShowLink
              key={show.anilist_id}
              id={show.anilist_id}
              title={titled(show)}
              facts={[
                formatOf(show),
                show.episodes_total !== null && t('show:episode_count_short', { count: show.episodes_total }),
                show.score !== null && t('show:score', { score: score.format(show.score / 10) }),
              ]}
              assetUrl={show.cover_url}
              color={show.cover_color}
            />
          ))}
        </Shows>
      )}

      {relations.length > 0 && (
        <Shows title={t('overlay.related')}>
          {relations.slice(0, 6).map((show) => (
            <ShowLink
              key={show.anilist_id}
              id={show.anilist_id}
              title={titled(show)}
              facts={[t(RELATIONS[show.relation as keyof typeof RELATIONS] ?? RELATIONS.OTHER), formatOf(show)]}
              assetUrl={show.cover_url}
              color={show.cover_color}
            />
          ))}
        </Shows>
      )}
    </>
  );
});
