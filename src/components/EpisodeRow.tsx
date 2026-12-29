// SPDX-License-Identifier: GPL-3.0-or-later
import { Check, Clock, HardDrive, TriangleAlert } from 'lucide-react';
import { useState, type ReactElement, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Badge } from './ui/Badge';
import { cn } from './ui/cn';
import { ProgressBar } from './ui/ProgressBar';
import { Spinner } from './ui/Spinner';
import { Tooltip } from './ui/Tooltip';

const downloads = {
  queued: { Icon: Clock, colour: 'text-text-secondary', key: 'episode.queued' },
  downloading: { Icon: Spinner, colour: 'text-info', key: 'episode.downloading' },
  downloaded: { Icon: HardDrive, colour: 'text-text-secondary', key: 'episode.downloaded' },
} as const;

export interface EpisodeRowProps {
  /** As the source writes it, so "12.5" stays "12.5". */
  number: string;
  /** Data, never translated. */
  title?: string;
  /** Optional 1-2 line episode synopsis from Kitsu. */
  synopsis?: string;
  /** Optional 16:9 episode frame preview image URL. */
  thumbnail?: string;
  /** Such as "12:04 of 23:40". */
  facts?: string;
  watched?: boolean;
  /** How far it was watched, from 0 to 1. */
  progress?: number;
  download?: keyof typeof downloads;
  /** The file that is here is possibly incomplete. Said beside `download`, whatever that is. */
  incomplete?: boolean;
  onClick?: () => void;
  /** Set while episodes are being chosen: a click ticks the row instead of playing it. */
  selected?: boolean;
  /** Beside the row, such as its menu. */
  actions?: ReactNode;
  /** Puts something around the row without what is beside it, such as a context menu. */
  wrap?: (row: ReactElement) => ReactNode;
}

export function EpisodeRow({
  number,
  title,
  synopsis,
  thumbnail,
  facts,
  watched,
  progress,
  download,
  incomplete,
  onClick,
  selected,
  actions,
  wrap,
}: EpisodeRowProps) {
  const { t } = useTranslation(['show', 'a11y']);
  const [thumbFailed, setThumbFailed] = useState(false);
  const status = download && downloads[download];
  const hasThumb = Boolean(thumbnail && !thumbFailed);

  const row = (
    <button
      type="button"
      onClick={onClick}
      role={selected === undefined ? undefined : 'checkbox'}
      aria-checked={selected}
      className="flex min-w-0 flex-1 flex-col rounded-sm px-3 text-start text-text hover:bg-surface-3 aria-checked:bg-selected"
    >
      <span
        className={cn(
          'flex w-full items-center gap-3',
          hasThumb ? 'min-h-14 py-1.5 2xl:min-h-18' : 'h-11 controller:h-14',
        )}
      >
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
        {hasThumb && thumbnail && (
          <span
            aria-hidden="true"
            className="relative block h-11 w-20 shrink-0 overflow-hidden rounded-sm bg-surface-3 2xl:h-15 2xl:w-27"
          >
            <img
              src={thumbnail}
              alt=""
              loading="lazy"
              className="size-full object-cover"
              onError={() => setThumbFailed(true)}
            />
          </span>
        )}
        <span className="flex w-5 shrink-0 text-success">
          {watched && <Check />}
          {watched && <span className="sr-only">{t('episode.watched')}</span>}
        </span>
        <span
          className={cn(
            'max-w-20 min-w-12 shrink-0 truncate text-numeric',
            // Muted text is too faint on the ticked row's fill.
            watched && (selected ? 'text-text-secondary' : 'text-text-muted'),
          )}
        >
          <span aria-hidden="true">{number}</span>
          <span className="sr-only">{t('episode.number', { number })}</span>
        </span>
        <span className="flex min-w-0 flex-1 flex-col justify-center">
          <span className="truncate">{title}</span>
          {synopsis && <span className="line-clamp-1 text-caption text-text-muted">{synopsis}</span>}
        </span>
        {facts && (
          // Muted text is too faint on the ticked row's fill.
          <span className={cn('shrink-0 text-numeric', selected ? 'text-text-secondary' : 'text-text-muted')}>
            {facts}
          </span>
        )}
        {incomplete && (
          <Badge icon={<TriangleAlert className="size-4 shrink-0 text-warning" />} className="shrink-0">
            {t('episode.incomplete')}
          </Badge>
        )}
        <span className="flex w-5 shrink-0">
          {status && (
            <>
              <status.Icon className={status.colour} />
              <span className="sr-only">{t(status.key)}</span>
            </>
          )}
        </span>
      </span>
      {progress !== undefined && <ProgressBar value={progress} label={t('a11y:watch_progress')} />}
    </button>
  );

  const main = title ? <Tooltip label={title}>{row}</Tooltip> : row;
  return (
    <div className="flex w-full items-center gap-1">
      {wrap ? wrap(main) : main}
      {actions && <span className="flex h-11 items-center controller:h-14">{actions}</span>}
    </div>
  );
}
