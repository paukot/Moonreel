// SPDX-License-Identifier: GPL-3.0-or-later
// Rich Episodes card for WatchScreen with per-episode frame thumbnails, titles, and synopses.
// Virtualized in list view so 1,000+ episode series stay responsive.
import { useVirtualizer } from '@tanstack/react-virtual';
import { ArrowUpDown, Check, LayoutGrid, List, Play } from 'lucide-react';
import { memo, useId, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import type { AnilistId } from '../../api/bindings/AnilistId';
import type { QueueItem } from '../../api/bindings/QueueItem';
import { cn } from '../../components/ui/cn';
import { ContextMenu } from '../../components/ui/ContextMenu';
import { IconButton } from '../../components/ui/IconButton';
import { MenuItem } from '../../components/ui/Menu';
import { Select, type SelectOption } from '../../components/ui/Select';
import { EpisodeFrame } from '../../features/player/EpisodeFrame';
import { QueueItems } from '../../features/player/QueueItems';
import { wantedShow } from '../../features/show/show';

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

interface ListProps {
  episodes: readonly WatchEpisodeEntry[];
  /** Nothing while another season is looked at than the one that plays. */
  currentEpisode: string | null;
  season: AnilistId | null;
  onPlay: (episode: WatchEpisodeEntry) => void;
  /** The episode as the queue takes it. */
  itemOf: (episode: WatchEpisodeEntry) => QueueItem | undefined;
}

export const WatchEpisodesSidebar = memo(function WatchEpisodesSidebar({
  seasons,
  onSeason,
  reversed,
  gridView,
  onToggleReversed,
  onToggleGridView,
  ...list
}: ListProps & {
  /** To choose from. Nothing where there is no other. */
  seasons: readonly SelectOption<number>[];
  onSeason: (season: AnilistId) => void;
  reversed: boolean;
  gridView: boolean;
  onToggleReversed: () => void;
  onToggleGridView: () => void;
}) {
  const { t } = useTranslation('player');
  const label = useId();
  const { season, currentEpisode, onPlay } = list;
  const episodes = reversed ? [...list.episodes].reverse() : list.episodes;
  if (episodes.length === 0 && seasons.length === 0) return null;

  return (
    <section
      aria-label={t('more.episodes')}
      className="flex flex-col overflow-hidden rounded-md bg-surface-2 light:border light:border-border"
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
      {season !== null && seasons.length > 0 && (
        <div className="border-b border-border/60 px-4 py-3">
          <span id={label} className="sr-only">
            {t('more.season')}
          </span>
          <Select aria-labelledby={label} value={season} options={seasons} onChange={onSeason} />
        </div>
      )}

      {gridView ? (
        <ul className="grid max-h-130 fade-edges grid-cols-5 gap-1.5 overflow-y-auto p-3 @lg:max-h-185 @xl:max-h-235">
          {episodes.map((ep) => {
            const current = ep.episode === currentEpisode;
            return (
              <li key={ep.episode}>
                <button
                  type="button"
                  aria-current={current ? 'true' : undefined}
                  onClick={() => onPlay(ep)}
                  className={cn(
                    'flex h-10 w-full items-center justify-center rounded-md text-label tabular-nums transition-colors duration-(--duration-fast) controller:h-12',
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
        // Another season is another list, which starts at its top.
        <EpisodeListView key={season} {...list} episodes={episodes} />
      )}
    </section>
  );
});

const VIRTUALIZE_THRESHOLD = 40;

function EpisodeListItem({
  ep,
  current,
  season,
  onPlay,
  itemOf,
}: Omit<ListProps, 'episodes' | 'currentEpisode'> & {
  ep: WatchEpisodeEntry;
  current: boolean;
}) {
  const { t } = useTranslation('player');
  const item = itemOf(ep);
  const row = (
    <button
      type="button"
      aria-current={current ? 'true' : undefined}
      onClick={() => onPlay(ep)}
      className={cn(
        'flex w-full items-start gap-3 rounded-sm p-2 text-start transition-colors duration-(--duration-fast)',
        current ? 'bg-accent-subtle ring-1 ring-accent' : 'bg-surface-1/60 hover:bg-surface-3',
      )}
    >
      <div className="relative shrink-0">
        <EpisodeFrame
          fileId={ep.fileId}
          show={wantedShow(season, null)}
          width={{ base: 28, '2xl': 36, wide: 42 }}
          className="w-28 rounded-sm @lg:w-36 @xl:w-42"
        />
        <span className="absolute start-1.5 bottom-1.5 rounded-sm bg-canvas/85 px-1.5 py-0.5 text-caption font-semibold text-text tabular-nums">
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
          <span className={cn('truncate text-caption', current ? 'text-text-secondary' : 'text-text-muted')}>
            {ep.fileName}
          </span>
        )}
        <div
          className={cn(
            'flex flex-wrap items-center gap-2 text-caption',
            current ? 'text-text-secondary' : 'text-text-muted',
          )}
        >
          {ep.resolution && <span>{ep.resolution}</span>}
          {ep.codec && <span>{ep.codec}</span>}
          {ep.airdate && <span className="ms-auto tabular-nums">{ep.airdate}</span>}
        </div>
      </div>
    </button>
  );
  if (!item) return row;
  return (
    <ContextMenu
      menu={
        <>
          <MenuItem icon={<Play />} onClick={() => onPlay(ep)}>
            {t('bar.play')}
          </MenuItem>
          <QueueItems item={item} />
        </>
      }
    >
      {row}
    </ContextMenu>
  );
}

function EpisodeListView(props: ListProps) {
  const { episodes, currentEpisode, ...rest } = props;
  if (episodes.length <= VIRTUALIZE_THRESHOLD) {
    return (
      <ul className="flex max-h-135 fade-edges flex-col gap-2 overflow-y-auto p-2.5 @lg:max-h-190 @xl:max-h-240">
        {episodes.map((ep) => (
          <li key={ep.episode}>
            <EpisodeListItem {...rest} ep={ep} current={ep.episode === currentEpisode} />
          </li>
        ))}
      </ul>
    );
  }
  return <VirtualizedEpisodeListView {...props} />;
}

function VirtualizedEpisodeListView({ episodes, currentEpisode, ...rest }: ListProps) {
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
    <div ref={scrollRef} className="max-h-135 fade-edges overflow-y-auto p-2.5 @lg:max-h-190 @xl:max-h-240">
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
              <EpisodeListItem {...rest} ep={ep} current={ep.episode === currentEpisode} />
            </li>
          );
        })}
      </ul>
    </div>
  );
}
