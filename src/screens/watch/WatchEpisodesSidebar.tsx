// SPDX-License-Identifier: GPL-3.0-or-later
// Rich Episodes card for WatchScreen with per-episode frame thumbnails, titles, and synopses.
// Virtualized in list view so 1,000+ episode series stay responsive.
import { useVirtualizer } from '@tanstack/react-virtual';
import { ArrowUpDown, Check, LayoutGrid, List } from 'lucide-react';
import { memo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { frameOf, type PictureSource } from '../../api/images';
import { Picture } from '../../components/Picture';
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

function safeThumb(fileId: number): PictureSource | null {
  try {
    return frameOf(fileId);
  } catch {
    return null;
  }
}

function EpisodeThumb({ fileId, fallback }: { fileId: number; fallback: PictureSource | null }) {
  const [failed, setFailed] = useState(false);
  const image = failed ? fallback : (safeThumb(fileId) ?? fallback);
  if (!image) return null;
  return (
    <Picture
      image={image}
      width={{ base: 28, '2xl': 36, wide: 42 }}
      lazy
      onFail={() => setFailed(true)}
      className="size-full"
    />
  );
}

export const WatchEpisodesSidebar = memo(function WatchEpisodesSidebar({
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
  fallbackThumb: PictureSource | null;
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
      className="flex flex-col overflow-hidden rounded-xl border border-border/70 bg-surface-2"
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
        <EpisodeListView episodes={episodes} currentEpisode={currentEpisode} fallbackThumb={fallbackThumb} />
      )}
    </section>
  );
});

const VIRTUALIZE_THRESHOLD = 40;

function EpisodeListItem({
  ep,
  current,
  fallbackThumb,
}: {
  ep: WatchEpisodeEntry;
  current: boolean;
  fallbackThumb: PictureSource | null;
}) {
  const { t } = useTranslation('player');
  return (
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
  );
}

function EpisodeListView({
  episodes,
  currentEpisode,
  fallbackThumb,
}: {
  episodes: readonly WatchEpisodeEntry[];
  currentEpisode: string;
  fallbackThumb: PictureSource | null;
}) {
  if (episodes.length <= VIRTUALIZE_THRESHOLD) {
    return (
      <ul className="flex max-h-[540px] flex-col gap-2 overflow-y-auto p-2.5 min-[2000px]:max-h-[960px] 2xl:max-h-[760px]">
        {episodes.map((ep) => (
          <li key={ep.episode}>
            <EpisodeListItem ep={ep} current={ep.episode === currentEpisode} fallbackThumb={fallbackThumb} />
          </li>
        ))}
      </ul>
    );
  }
  return (
    <VirtualizedEpisodeListView episodes={episodes} currentEpisode={currentEpisode} fallbackThumb={fallbackThumb} />
  );
}

function VirtualizedEpisodeListView({
  episodes,
  currentEpisode,
  fallbackThumb,
}: {
  episodes: readonly WatchEpisodeEntry[];
  currentEpisode: string;
  fallbackThumb: PictureSource | null;
}) {
  const scrollRef = useRef<HTMLDivElement>(null);

  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: episodes.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 92,
    overscan: 6,
    initialRect: { width: 384, height: 540 },
  });

  const rows = virtualizer.getVirtualItems();

  return (
    <div ref={scrollRef} className="max-h-[540px] overflow-y-auto p-2.5 min-[2000px]:max-h-[960px] 2xl:max-h-[760px]">
      <ul className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
        {rows.map((vRow) => {
          const ep = episodes[vRow.index]!;
          return (
            <li
              key={ep.episode}
              data-index={vRow.index}
              ref={virtualizer.measureElement}
              className="absolute inset-x-0 top-0 pb-2"
              style={{ transform: `translateY(${vRow.start}px)` }}
            >
              <EpisodeListItem ep={ep} current={ep.episode === currentEpisode} fallbackThumb={fallbackThumb} />
            </li>
          );
        })}
      </ul>
    </div>
  );
}
