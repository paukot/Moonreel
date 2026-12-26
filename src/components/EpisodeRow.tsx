// SPDX-License-Identifier: GPL-3.0-or-later
import { Check, Download, HardDrive } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { cn } from './ui/cn';
import { ProgressBar } from './ui/ProgressBar';
import { Tooltip } from './ui/Tooltip';

const downloads = {
  downloading: { Icon: Download, colour: 'text-info', key: 'episode.downloading' },
  downloaded: { Icon: HardDrive, colour: 'text-text-secondary', key: 'episode.downloaded' },
} as const;

export interface EpisodeRowProps {
  /** As the source writes it, so "12.5" stays "12.5". */
  number: string;
  /** Data, never translated. */
  title?: string;
  /** Such as "12:04 of 23:40". */
  facts?: string;
  watched?: boolean;
  /** How far it was watched, from 0 to 1. */
  progress?: number;
  download?: keyof typeof downloads;
  onClick?: () => void;
}

export function EpisodeRow({ number, title, facts, watched, progress, download, onClick }: EpisodeRowProps) {
  const { t } = useTranslation(['show', 'a11y']);
  const status = download && downloads[download];

  const row = (
    <button
      type="button"
      onClick={onClick}
      className="flex w-full flex-col rounded-sm px-3 text-start text-text hover:bg-surface-3"
    >
      <span className="flex h-11 w-full items-center gap-3 controller:h-14">
        <span className="flex w-5 shrink-0 text-success">
          {watched && <Check />}
          {watched && <span className="sr-only">{t('episode.watched')}</span>}
        </span>
        <span className={cn('max-w-20 min-w-12 shrink-0 truncate text-numeric', watched && 'opacity-60')}>
          <span aria-hidden="true">{number}</span>
          <span className="sr-only">{t('episode.number', { number })}</span>
        </span>
        <span className="min-w-0 flex-1 truncate">{title}</span>
        {facts && <span className="shrink-0 text-numeric text-text-muted">{facts}</span>}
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

  return title ? <Tooltip label={title}>{row}</Tooltip> : row;
}
