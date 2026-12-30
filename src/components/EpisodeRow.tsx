// SPDX-License-Identifier: GPL-3.0-or-later
import { Check, HardDrive } from 'lucide-react';
import { useState, type ReactElement, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { PictureSource } from '../api/images';
import { Facts } from './Facts';
import { Picture } from './Picture';
import { cn } from './ui/cn';
import { ProgressBar } from './ui/ProgressBar';
import { Tooltip } from './ui/Tooltip';

export interface EpisodeRowProps {
  /** As the source writes it, so "12.5" stays "12.5". */
  number: string;
  /** Data, never translated. */
  title?: string;
  synopsis?: string;
  /** A frame of the episode, 16:9. */
  thumbnail?: PictureSource;
  /** Such as "12:04 of 23:40" and the tags of the file. */
  facts?: readonly string[];
  /** How long it is, such as "24 min". */
  length?: string;
  watched?: boolean;
  /** How far it was watched, from 0 to 1. */
  progress?: number;
  /** For the list of a page: a large frame, and more about the episode. */
  roomy?: boolean;
  /** No file of it is on this computer: it says so, and there is nothing to press. */
  absent?: boolean;
  /** Keeps the room of a frame, beside rows that have one. */
  framed?: boolean;
  onClick?: () => void;
  /** Set while episodes are being chosen: a click ticks the row instead of playing it. */
  selected?: boolean;
  /** Beside the row, such as its menu. */
  actions?: ReactNode;
  /** Puts something around the row without what is beside it, such as a context menu. */
  wrap?: (row: ReactElement) => ReactNode;
}

const FRAMES = {
  small: { box: 'w-20 2xl:w-27', width: { base: 20, '2xl': 27 } },
  large: { box: 'w-28 @sm:w-40 @lg:w-48', width: { base: 40, wide: 48 } },
} as const;

export function EpisodeRow({
  number,
  title,
  synopsis,
  thumbnail,
  facts = [],
  length,
  watched,
  progress,
  roomy,
  absent,
  framed,
  onClick,
  selected,
  actions,
  wrap,
}: EpisodeRowProps) {
  const { t } = useTranslation(['show', 'a11y', 'local']);
  const [failed, setFailed] = useState<string>();
  const frame = thumbnail?.src === failed ? undefined : thumbnail;
  const { box, width } = FRAMES[roomy ? 'large' : 'small'];
  // Muted text is too faint on the ticked row's fill.
  const quiet = selected ? 'text-text-secondary' : 'text-text-muted';
  const said = absent ? [...facts, t('local:show.not_here')] : facts;
  // The number alone says too little beside a large frame.
  const unnamed = roomy && !title;
  const onFrame = roomy && (frame || framed);
  const bar = progress !== undefined && <ProgressBar value={progress} label={t('a11y:watch_progress')} />;
  const pressed = selected !== undefined || !absent;

  const inside = (
    <>
      <span className={cn('flex w-full items-center gap-3', frame || framed ? 'min-h-14 py-1.5' : 'min-h-11 py-1.5')}>
        {selected !== undefined && (
          <span
            aria-hidden="true"
            className={cn(
              'flex size-5 shrink-0 items-center justify-center rounded-sm border',
              selected ? 'border-accent bg-accent text-on-accent' : 'border-control-border bg-surface-1',
            )}
          >
            {selected && <Check className="size-4" />}
          </span>
        )}
        {(frame || framed) && (
          <span className={cn('relative shrink-0 overflow-hidden rounded-sm', box)}>
            <span
              aria-hidden="true"
              className="flex aspect-video items-center justify-center bg-surface-3 text-text-muted"
            >
              {frame ? (
                <Picture image={frame} width={width} lazy className="size-full" onFail={() => setFailed(frame.src)} />
              ) : (
                absent && <HardDrive className="opacity-50" />
              )}
            </span>
            {onFrame && <span className="absolute inset-x-0 bottom-0">{bar}</span>}
          </span>
        )}
        <span className="flex w-5 shrink-0 text-success">
          {watched && <Check />}
          {watched && <span className="sr-only">{t('episode.watched')}</span>}
        </span>
        <span className={cn('max-w-20 min-w-8 shrink-0 truncate text-numeric', (watched || absent) && quiet)}>
          <span aria-hidden="true">{number}</span>
          {!unnamed && <span className="sr-only">{t('episode.number', { number })}</span>}
        </span>
        <span className="flex min-w-0 flex-1 flex-col justify-center gap-0.5">
          <span className={cn('truncate', roomy && 'text-label', absent && quiet)}>
            {unnamed ? t('episode.number', { number }) : title}
          </span>
          {synopsis && (
            <span
              // Kitsu writes it in English.
              lang="en"
              className={cn('text-caption', quiet, roomy ? 'line-clamp-2 max-w-prose @max-sm:hidden' : 'line-clamp-1')}
            >
              {synopsis}
            </span>
          )}
          {roomy && said.length > 0 && (
            <span className={cn('flex flex-wrap text-caption *:max-w-full *:truncate', quiet)}>
              <Facts facts={said} />
            </span>
          )}
        </span>
        {!roomy && said.length > 0 && (
          <span className={cn('flex shrink-0 text-numeric', quiet)}>
            <Facts facts={said} />
          </span>
        )}
        {length && <span className={cn('shrink-0 text-numeric', quiet)}>{length}</span>}
      </span>
      {!onFrame && bar}
    </>
  );
  const look = 'flex min-w-0 flex-1 flex-col rounded-sm px-3 text-start text-text controller:min-h-14';
  const row = pressed ? (
    <button
      type="button"
      onClick={onClick}
      role={selected === undefined ? undefined : 'checkbox'}
      aria-checked={selected}
      className={cn(look, 'hover:bg-surface-3 aria-checked:bg-selected')}
    >
      {inside}
    </button>
  ) : (
    <div className={look}>{inside}</div>
  );

  const main = title ? <Tooltip label={title}>{row}</Tooltip> : row;
  return (
    <div className="flex w-full items-center gap-1">
      {wrap ? wrap(main) : main}
      {actions && <span className="flex h-11 items-center controller:h-14">{actions}</span>}
    </div>
  );
}
