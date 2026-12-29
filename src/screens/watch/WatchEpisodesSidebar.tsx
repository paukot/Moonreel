// SPDX-License-Identifier: GPL-3.0-or-later
// Rich Episodes card for WatchScreen with per-episode frame thumbnails, titles, and synopses.
import { ArrowUpDown, Check, LayoutGrid, List } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { episodeThumbUrl } from '../../api/images';
import { cn } from '../../components/ui/cn';
import { IconButton } from '../../components/ui/IconButton';
import { sendPlayer } from '../../features/player/play';

export interface WatchEpisodeEntry {
  fileId: number;
  episode: string;
  fileName: string;
  title?: string | null;
  synopsis?: string | null;
  airdate?: string | null;
  resolution: string | null;
  codec: string | null;
  audio: string | null;
  watched: boolean;
}

function safeThumb(fileId: number): string | null {
  try {
    return episodeThumbUrl(fileId);
  } catch {
    return null;
  }
}

function EpisodeThumb({ fileId, fallback }: { fileId: number; fallback: string | null }) {
  const [failed, setFailed] = useState(false);
  const src = failed ? fallback : (safeThumb(fileId) ?? fallback);
  if (!src) return null;
  return (
    <img
      src={src}
      alt=""
      aria-hidden="true"
      loading="lazy"
      onError={() => {
        if (!failed) setFailed(true);
      }}
      className="size-full object-cover"
    />
  );
}

export function WatchEpisodesSidebar({
  episodes,
  currentEpisode,
  fallbackThumb,
  reversed,
  gridView,
  onToggleReversed,
  onToggleGridView,
}: {
  episodes: readonly WatchEpisodeEntry[];
  currentEpisode: string;
  fallbackThumb: string | null;
  reversed: boolean;
  gridView: boolean;
  onToggleReversed: () => void;
  onToggleGridView: () => void;
}) {
  const { t } = useTranslation('player');
  if (episodes.length === 0) return null;

  return (
    <section
      aria-label={t('more.episodes')}
      className="rounded-2xl flex flex-col overflow-hidden border border-border/70 bg-surface-2"
    >
      <div className="flex items-center justify-between gap-2 border-b border-border/60 px-4 py-3">
        <div className="flex items-center gap-2">
          <h2 className="text-heading">{t('more.episodes')}</h2>
          <span className="text-caption text-text-muted tabular-nums">{episodes.length}</span>
        </div>
        <div className="flex items-center gap-1">
          <IconButton
            label={t('overlay.reverse_order')}
            icon={<ArrowUpDown />}
            onClick={onToggleReversed}
            aria-pressed={reversed}
          />
          <IconButton
            label={gridView ? t('overlay.view_list') : t('overlay.view_grid')}
            icon={gridView ? <List /> : <LayoutGrid />}
            onClick={onToggleGridView}
          />
        </div>
      </div>

      {gridView ? (
        <ul className="grid max-h-[520px] grid-cols-5 gap-1.5 overflow-y-auto p-3 min-[2000px]:max-h-[940px] 2xl:max-h-[740px]">
          {episodes.map((ep) => {
            const current = ep.episode === currentEpisode;
            return (
              <li key={ep.episode}>
                <button
                  type="button"
                  aria-current={current ? 'true' : undefined}
                  onClick={() => void sendPlayer({ play_episode: ep.episode })}
                  className={cn(
                    'flex h-10 w-full items-center justify-center rounded-lg text-label tabular-nums transition-colors',
                    current
                      ? 'bg-accent font-semibold text-on-accent'
                      : ep.watched
                        ? 'bg-surface-3/60 text-text-muted hover:bg-surface-3 hover:text-text'
                        : 'bg-surface-3 text-text hover:bg-accent-subtle hover:text-accent',
                  )}
                >
                  {ep.episode}
                </button>
              </li>
            );
          })}
        </ul>
      ) : (
        <ul className="flex max-h-[540px] flex-col gap-2 overflow-y-auto p-2.5 min-[2000px]:max-h-[960px] 2xl:max-h-[760px]">
          {episodes.map((ep) => {
            const current = ep.episode === currentEpisode;
            return (
              <li key={ep.episode}>
                <button
                  type="button"
                  aria-current={current ? 'true' : undefined}
                  onClick={() => void sendPlayer({ play_episode: ep.episode })}
                  className={cn(
                    'flex w-full items-start gap-3 rounded-xl p-2 text-start transition-colors',
                    current ? 'bg-accent-subtle ring-1 ring-accent' : 'bg-surface-1/60 hover:bg-surface-3',
                  )}
                >
                  <div className="relative h-16 w-28 shrink-0 overflow-hidden rounded-lg bg-surface-3 min-[2000px]:h-24 min-[2000px]:w-42 2xl:h-20 2xl:w-36">
                    <EpisodeThumb fileId={ep.fileId} fallback={fallbackThumb} />
                    <span className="rounded absolute start-1.5 bottom-1.5 bg-canvas/85 px-1.5 py-0.5 text-[11px] font-semibold text-text tabular-nums">
                      {t('overlay.ep_badge', { episode: ep.episode })}
                    </span>
                  </div>
                  <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <div className="flex items-center justify-between gap-2">
                      <span className={cn('truncate text-body font-medium', current ? 'text-accent' : 'text-text')}>
                        {ep.title || t('overlay.episode', { episode: ep.episode })}
                      </span>
                      {ep.watched && <Check className="size-4 shrink-0 text-accent" aria-hidden="true" />}
                    </div>
                    {ep.synopsis ? (
                      <p className="line-clamp-2 text-caption text-text-secondary">{ep.synopsis}</p>
                    ) : (
                      <span className="truncate text-caption text-text-muted">{ep.fileName}</span>
                    )}
                    <div className="flex flex-wrap items-center gap-2 text-caption text-text-muted">
                      {ep.resolution && <span>{[ep.resolution, ep.codec].filter(Boolean).join(' · ')}</span>}
                      {ep.airdate && <span className="ms-auto tabular-nums">{ep.airdate}</span>}
                    </div>
                  </div>
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
