// SPDX-License-Identifier: GPL-3.0-or-later
// AniList-style left metadata sidebar for ShowScreen.
import { FolderOpen, HardDrive, Star } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { LocalMediaFile } from '../../api/bindings/LocalMediaFile';
import type { ShowInfo } from '../../api/bindings/ShowInfo';
import { commands } from '../../api/commands';
import { Badge } from '../../components/ui/Badge';
import { Button } from '../../components/ui/Button';
import { cn } from '../../components/ui/cn';
import { titleLang } from '../../features/show/facts';

const SIDEBAR_FORMATS = {
  TV: 'format.tv',
  MOVIE: 'format.movie',
  OVA: 'format.ova',
  ONA: 'format.ona',
  SPECIAL: 'format.special',
  TV_SHORT: 'format.tv_short',
} as const;

const SIDEBAR_STATUSES = {
  FINISHED: 'status.finished',
  RELEASING: 'status.releasing',
  NOT_YET_RELEASED: 'status.not_yet_released',
  CANCELLED: 'status.cancelled',
  HIATUS: 'status.hiatus',
} as const;

const SIDEBAR_SEASONS = {
  WINTER: 'meta.seasons.WINTER',
  SPRING: 'meta.seasons.SPRING',
  SUMMER: 'meta.seasons.SUMMER',
  FALL: 'meta.seasons.FALL',
} as const;

const SIDEBAR_SOURCES = {
  ORIGINAL: 'meta.sources.ORIGINAL',
  MANGA: 'meta.sources.MANGA',
  LIGHT_NOVEL: 'meta.sources.LIGHT_NOVEL',
  VISUAL_NOVEL: 'meta.sources.VISUAL_NOVEL',
  VIDEO_GAME: 'meta.sources.VIDEO_GAME',
  NOVEL: 'meta.sources.NOVEL',
  WEB_NOVEL: 'meta.sources.WEB_NOVEL',
  DOUJINSHI: 'meta.sources.DOUJINSHI',
  ANIME: 'meta.sources.ANIME',
  OTHER: 'meta.sources.OTHER',
} as const;

function formatIsoDate(iso: string | null, lang: string): string | null {
  if (!iso) return null;
  const [year, month, day] = iso.split('-').map(Number);
  if (!year) return null;
  const date = new Date(Date.UTC(year, (month || 1) - 1, day || 1));
  return new Intl.DateTimeFormat(lang, {
    year: 'numeric',
    month: month ? 'short' : undefined,
    day: day ? 'numeric' : undefined,
    timeZone: 'UTC',
  }).format(date);
}

/** AniList-style left metadata sidebar with score pill, local files card, and show specs. */
export function MetadataSidebar({
  info,
  firstLocal,
  localCount,
  localTags,
}: {
  info: ShowInfo | null;
  firstLocal: LocalMediaFile | undefined;
  localCount: number;
  localTags: string[];
}) {
  const { t, i18n } = useTranslation(['show', 'local']);
  const [showSpoilers, setShowSpoilers] = useState(false);

  const formatKey = info?.format ? SIDEBAR_FORMATS[info.format as keyof typeof SIDEBAR_FORMATS] : undefined;
  const statusKey = info?.status ? SIDEBAR_STATUSES[info.status as keyof typeof SIDEBAR_STATUSES] : undefined;
  const seasonKey = info?.season ? SIDEBAR_SEASONS[info.season as keyof typeof SIDEBAR_SEASONS] : undefined;
  const sourceKey = info?.source ? SIDEBAR_SOURCES[info.source as keyof typeof SIDEBAR_SOURCES] : undefined;
  const seasonLabel =
    seasonKey && info?.season_year
      ? `${t(seasonKey)} ${info.season_year}`
      : seasonKey
        ? t(seasonKey)
        : info?.season_year
          ? String(info.season_year)
          : null;
  const startDate = formatIsoDate(info?.start_date ?? null, i18n.language);
  const endDate = formatIsoDate(info?.end_date ?? null, i18n.language);

  const rows: Array<{ label: string; value: string; lang?: string }> = [];
  if (formatKey) rows.push({ label: t('meta.format'), value: t(formatKey) });
  if (info?.episodes_total != null) rows.push({ label: t('meta.episodes'), value: String(info.episodes_total) });
  if (info?.duration_min != null) {
    rows.push({ label: t('meta.duration'), value: t('minutes', { number: info.duration_min }) });
  }
  if (statusKey) rows.push({ label: t('meta.status'), value: t(statusKey) });
  if (startDate) rows.push({ label: t('meta.start_date'), value: t('meta.date_value', { date: startDate }) });
  if (endDate) rows.push({ label: t('meta.end_date'), value: t('meta.date_value', { date: endDate }) });
  if (seasonLabel) rows.push({ label: t('meta.season'), value: seasonLabel });
  if (info?.score != null) {
    rows.push({ label: t('meta.average_score'), value: t('meta.score_percent', { score: info.score }) });
  }
  if (info?.popularity != null) {
    rows.push({ label: t('meta.popularity'), value: new Intl.NumberFormat(i18n.language).format(info.popularity) });
  }
  if (info?.favourites != null) {
    rows.push({ label: t('meta.favorites'), value: new Intl.NumberFormat(i18n.language).format(info.favourites) });
  }
  if (info && info.studios.length > 0) {
    rows.push({ label: t('meta.studios'), value: info.studios.map(({ name }) => name).join(', ') });
  }
  if (info && info.producers.length > 0) {
    rows.push({ label: t('meta.producers'), value: info.producers.map(({ name }) => name).join(', ') });
  }
  if (sourceKey) rows.push({ label: t('meta.source'), value: t(sourceKey) });
  if (info?.hashtag) rows.push({ label: t('meta.hashtag'), value: info.hashtag });
  if (info?.title_romaji) rows.push({ label: t('meta.romaji'), value: info.title_romaji });
  if (info?.title_english) rows.push({ label: t('meta.english'), value: info.title_english });
  if (info?.title_native) {
    rows.push({ label: t('meta.native'), value: info.title_native, lang: titleLang(info.title_native) });
  }

  const allTags = info?.tags ?? [];
  const spoilerCount = allTags.filter((tag) => tag.is_spoiler).length;
  const visibleTags = showSpoilers ? allTags : allTags.filter((tag) => !tag.is_spoiler);

  return (
    <aside aria-label={t('meta.title')} className="flex flex-col gap-3">
      {info?.score != null && (
        <div className="flex items-center gap-2.5 rounded-lg bg-surface-2 px-3.5 py-2.5">
          <Star className="size-4 shrink-0 text-accent" aria-hidden="true" />
          <span className="text-label text-text">{t('meta.score_percent', { score: info.score })}</span>
          <span className="text-caption text-text-muted">{t('meta.average_score')}</span>
        </div>
      )}

      {firstLocal && (
        <div className="flex flex-col gap-2.5 rounded-lg border border-border/70 bg-surface-2 p-3.5">
          <div className="flex items-center justify-between gap-2">
            <span className="text-caption font-medium text-text-secondary">{t('meta.local_files')}</span>
            <Badge icon={<HardDrive />}>
              {localCount > 0 ? t('local:badge.episodes', { count: localCount }) : t('local:badge.on_disk')}
            </Badge>
          </div>
          {localTags.length > 0 && (
            <div className="flex flex-wrap gap-1.5">
              {localTags.map((tag) => (
                <span key={tag} className="rounded-full bg-surface-3 px-2 py-0.5 text-caption text-text-secondary">
                  {tag}
                </span>
              ))}
            </div>
          )}
          <Button variant="ghost" icon={<FolderOpen />} onClick={() => void commands.local_reveal_file(firstLocal.id)}>
            {t('local:show.reveal_folder')}
          </Button>
        </div>
      )}

      {(rows.length > 0 || (info && info.genres.length > 0)) && (
        <dl className="flex flex-col gap-3 rounded-lg bg-surface-2 p-4">
          {rows.map((row) => (
            <div key={row.label} className="flex flex-col gap-0.5">
              <dt className="text-caption font-medium text-text-secondary">{row.label}</dt>
              <dd lang={row.lang} className="text-caption wrap-anywhere text-text-muted">
                {row.value}
              </dd>
            </div>
          ))}
          {info && info.genres.length > 0 && (
            <div className="flex flex-col gap-1">
              <dt className="text-caption font-medium text-text-secondary">{t('genres')}</dt>
              <dd lang="en" className="flex flex-wrap gap-1.5">
                {info.genres.map((genre) => (
                  <span key={genre} className="rounded-full bg-surface-3 px-2 py-0.5 text-caption text-text-secondary">
                    {genre}
                  </span>
                ))}
              </dd>
            </div>
          )}
        </dl>
      )}

      {allTags.length > 0 && (
        <div className="flex flex-col gap-2 rounded-lg bg-surface-2 p-4">
          <p className="text-caption font-medium text-text-secondary">{t('meta.tags')}</p>
          <ul className="flex flex-col gap-1.5">
            {visibleTags.map((tag) => (
              <li
                key={tag.name}
                lang="en"
                className="flex items-center justify-between gap-2 rounded-md bg-surface-3/60 px-2.5 py-1 text-caption"
              >
                <span className={cn('truncate', tag.is_spoiler ? 'text-accent' : 'text-text-secondary')}>
                  {tag.name}
                </span>
                {tag.rank != null && (
                  <span className="shrink-0 text-text-muted tabular-nums">
                    {t('meta.tag_rank', { rank: tag.rank })}
                  </span>
                )}
              </li>
            ))}
          </ul>
          {spoilerCount > 0 && (
            <Button variant="ghost" onClick={() => setShowSpoilers((s) => !s)}>
              {showSpoilers ? t('meta.hide_spoilers') : t('meta.show_spoilers', { count: spoilerCount })}
            </Button>
          )}
        </div>
      )}
    </aside>
  );
}
