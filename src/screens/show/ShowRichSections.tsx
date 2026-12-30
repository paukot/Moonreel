// SPDX-License-Identifier: GPL-3.0-or-later
// AniList-style Characters & Voice Actors, Staff, and "More like this" Recommendations sections
// for ShowScreen.
import { HardDrive, Star, User } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from 'react-router';
import type { CharacterEntry } from '../../api/bindings/CharacterEntry';
import type { Recommendation } from '../../api/bindings/Recommendation';
import type { StaffEntry } from '../../api/bindings/StaffEntry';
import type { TitleLanguage } from '../../api/bindings/TitleLanguage';
import { anilistPicture, coverOf, type PictureSource } from '../../api/images';
import { Picture } from '../../components/Picture';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { useLocalAvailabilityMap } from '../../features/local/queries';
import { showTitle, titleLang } from '../../features/show/facts';
import { showPath } from '../../features/show/show';

const ROLES = {
  MAIN: 'role.MAIN',
  SUPPORTING: 'role.SUPPORTING',
  BACKGROUND: 'role.BACKGROUND',
} as const;

function Avatar({ url, className }: { url: string | null | undefined; className?: string }) {
  const [failed, setFailed] = useState(false);
  const image = failed ? undefined : anilistPicture(url);
  return (
    <span
      aria-hidden="true"
      className={
        className ?? 'flex h-20 w-15 shrink-0 items-center justify-center overflow-hidden bg-surface-3 text-text-muted'
      }
    >
      {image ? (
        <Picture image={image} width={{ base: 15 }} lazy className="size-full" onFail={() => setFailed(true)} />
      ) : (
        <User className="size-5 opacity-50" />
      )}
    </span>
  );
}

export function ShowCharacters({ characters }: { characters: readonly CharacterEntry[] }) {
  const { t } = useTranslation('show');
  const [expanded, setExpanded] = useState(false);
  if (characters.length === 0) return null;
  const visible = expanded ? characters : characters.slice(0, 6);

  return (
    <section aria-labelledby="show-characters" className="flex flex-col gap-3">
      <div className="flex items-center justify-between gap-3">
        <h2 id="show-characters" className="text-title">
          {t('characters')}
        </h2>
        {characters.length > 6 && (
          <Button variant="ghost" onClick={() => setExpanded((v) => !v)}>
            {expanded ? t('show_less') : t('show_all', { count: characters.length })}
          </Button>
        )}
      </div>
      <ul className="grid grid-cols-1 gap-3 md:grid-cols-2 2xl:grid-cols-3">
        {visible.map((ch, idx) => {
          const roleKey = ch.role ? ROLES[ch.role as keyof typeof ROLES] : undefined;
          return (
            <li key={`${ch.name}-${idx}`} className="flex min-h-20 overflow-hidden rounded-lg bg-surface-2 text-text">
              <Avatar url={ch.image_url} />
              <div className="flex min-w-0 flex-1 flex-col justify-between p-2.5">
                <p className="line-clamp-2 text-label">{ch.name}</p>
                {roleKey && <p className="text-caption text-text-muted">{t(roleKey)}</p>}
              </div>
              {ch.va_name && (
                <>
                  <div className="flex min-w-0 flex-1 flex-col justify-between p-2.5 text-end">
                    <p className="line-clamp-2 text-label text-text-secondary">{ch.va_name}</p>
                    {ch.va_lang && <p className="text-caption text-text-muted">{ch.va_lang}</p>}
                  </div>
                  <Avatar url={ch.va_image_url} />
                </>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

export function ShowStaff({ staff }: { staff: readonly StaffEntry[] }) {
  const { t } = useTranslation('show');
  const [expanded, setExpanded] = useState(false);
  if (staff.length === 0) return null;
  const visible = expanded ? staff : staff.slice(0, 6);

  return (
    <section aria-labelledby="show-staff" className="flex flex-col gap-3">
      <div className="flex items-center justify-between gap-3">
        <h2 id="show-staff" className="text-title">
          {t('staff')}
        </h2>
        {staff.length > 6 && (
          <Button variant="ghost" onClick={() => setExpanded((v) => !v)}>
            {expanded ? t('show_less') : t('show_all', { count: staff.length })}
          </Button>
        )}
      </div>
      <ul className="grid grid-cols-1 gap-3 sm:grid-cols-2 2xl:grid-cols-3">
        {visible.map((person, idx) => (
          <li
            key={`${person.name}-${person.role ?? idx}`}
            className="flex min-h-20 overflow-hidden rounded-lg bg-surface-2 text-text"
          >
            <Avatar url={person.image_url} />
            <div className="flex min-w-0 flex-1 flex-col justify-between p-2.5">
              <p className="line-clamp-2 text-label">{person.name}</p>
              {person.role && <p className="line-clamp-1 text-caption text-text-muted">{person.role}</p>}
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

function RecPoster({ rec }: { rec: Recommendation }) {
  const [failed, setFailed] = useState(false);
  let image: PictureSource | undefined;
  if (!failed) {
    image = anilistPicture(rec.cover_url);
    if (!image) {
      try {
        image = coverOf(rec.anilist_id);
      } catch {
        image = undefined;
      }
    }
  }
  return (
    <span
      aria-hidden="true"
      className="relative block aspect-2/3 w-full overflow-hidden rounded-lg bg-surface-3"
      style={rec.cover_color ? { backgroundColor: rec.cover_color } : undefined}
    >
      {image && (
        <Picture image={image} width={{ base: 60 }} lazy className="size-full" onFail={() => setFailed(true)} />
      )}
    </span>
  );
}

export function ShowRecommendations({
  recommendations,
  language,
}: {
  recommendations: readonly Recommendation[];
  language: TitleLanguage;
}) {
  const { t } = useTranslation(['show', 'local']);
  const localMap = useLocalAvailabilityMap();
  const [expanded, setExpanded] = useState(false);
  if (recommendations.length === 0) return null;
  const visible = expanded ? recommendations : recommendations.slice(0, 12);

  return (
    <section aria-labelledby="show-recommendations" className="flex flex-col gap-3">
      <div className="flex items-center justify-between gap-3">
        <h2 id="show-recommendations" className="text-title">
          {t('more_like_this')}
        </h2>
        {recommendations.length > 12 && (
          <Button variant="ghost" onClick={() => setExpanded((v) => !v)}>
            {expanded ? t('show_less') : t('show_all', { count: recommendations.length })}
          </Button>
        )}
      </div>
      <ul className="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 xl:grid-cols-5 2xl:grid-cols-6">
        {visible.map((rec) => {
          const title = showTitle({ ...rec, title_native: null }, language) ?? t('untitled');
          const avail = localMap.get(rec.anilist_id)?.availability;
          return (
            <li key={rec.anilist_id}>
              <Link
                to={showPath({ anilist: rec.anilist_id })}
                className="group flex flex-col gap-2 rounded-lg text-text"
              >
                <div className="relative">
                  <RecPoster rec={rec} />
                  {avail?.has_files && (
                    <span className="absolute inset-x-2 top-2 flex">
                      <Badge icon={<HardDrive />} tone="accent">
                        {avail.movie_count > 0 && avail.episode_count === 0
                          ? t('local:badge.on_disk_movie')
                          : avail.episode_count > 0
                            ? t('local:badge.on_disk_episodes', { count: avail.episode_count })
                            : t('local:badge.on_disk')}
                      </Badge>
                    </span>
                  )}
                </div>
                <div className="flex flex-col gap-0.5 px-0.5">
                  <span lang={titleLang(title)} className="line-clamp-2 text-label group-hover:underline">
                    {title}
                  </span>
                  <span className="flex items-center gap-2 text-caption text-text-muted">
                    {rec.format && <span>{rec.format}</span>}
                    {rec.score != null && (
                      <span className="inline-flex items-center gap-0.5 text-accent">
                        <Star className="size-3" aria-hidden="true" />
                        {t('meta.score_percent', { score: rec.score })}
                      </span>
                    )}
                  </span>
                </div>
              </Link>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
