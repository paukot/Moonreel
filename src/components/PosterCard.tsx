// SPDX-License-Identifier: GPL-3.0-or-later
import { Play } from 'lucide-react';
import { useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Badge } from './ui/Badge';
import { cn } from './ui/cn';
import { ProgressBar } from './ui/ProgressBar';
import { Skeleton } from './ui/Skeleton';
import { Tooltip } from './ui/Tooltip';

const widths = { default: 'w-37 controller:w-46', large: 'w-46' };

export interface PosterCardProps {
  /** The show's title: data, never translated. */
  title: string;
  /** The language of a title in another script than the page's. */
  lang?: string;
  /** The line below it, such as "Ep 7 · 12 min left". */
  facts?: string;
  image?: string;
  size?: keyof typeof widths;
  /** How far the episode was watched, from 0 to 1. */
  progress?: number;
  badge?: {
    icon: ReactNode;
    label: string;
    /** Makes it a control of its own, beside the card. `name` says which show's it is. */
    action?: { name: string; onClick: () => void };
  };
  onClick?: () => void;
}

export function PosterCard({ title, lang, facts, image, size = 'default', progress, badge, onClick }: PosterCardProps) {
  const { t, i18n } = useTranslation('a11y');
  const id = useId();
  // The card is in the title's language; what the interface says on it is not.
  const own = lang && i18n.language;
  // Which address failed, so that a new one is tried again.
  const [failed, setFailed] = useState<string>();
  const described = [badge && `${id}-badge`, facts && `${id}-facts`].filter(Boolean).join(' ');

  const action = badge?.action;
  const mark = badge && <Badge icon={badge.icon}>{badge.label}</Badge>;
  const card = (
    <Tooltip label={title}>
      <button
        type="button"
        onClick={onClick}
        aria-labelledby={`${id}-title`}
        lang={lang}
        aria-describedby={described || undefined}
        className={cn(
          'group flex flex-col overflow-hidden rounded-md bg-surface-2 text-start text-text hover:bg-surface-3',
          'transition-[scale] duration-(--duration-base) ease-standard focus-visible:scale-(--focus-scale)',
          widths[size],
        )}
      >
        <span className="relative block aspect-2/3 w-full">
          {image && image !== failed ? (
            <img src={image} alt={title} className="size-full object-cover" onError={() => setFailed(image)} />
          ) : (
            // The title again, where the art should be: the card's name already says it.
            <span aria-hidden="true" className="flex size-full items-center justify-center bg-surface-3 p-3">
              <span className="line-clamp-4 text-center text-label wrap-anywhere">{title}</span>
            </span>
          )}
          <span className="absolute inset-0 m-auto flex size-12 items-center justify-center rounded-full bg-video/40 text-on-video/90 opacity-0 transition-opacity duration-(--duration-fast) group-hover:opacity-100 group-focus-visible:opacity-100">
            <Play />
          </span>
          {badge && !action && (
            <span id={`${id}-badge`} lang={own} className="absolute inset-x-2 top-2 flex">
              {mark}
            </span>
          )}
          {progress !== undefined && (
            <ProgressBar
              value={progress}
              label={t('watch_progress')}
              onPicture
              className="absolute inset-x-0 bottom-0"
            />
          )}
        </span>
        <span className="flex w-full flex-col gap-1 p-2">
          <span
            id={`${id}-title`}
            // Room for both lines and for the one below, so that every card of a grid is as tall.
            className={cn('line-clamp-2 min-h-[2lh] wrap-anywhere', size === 'large' ? 'text-body-lg' : 'text-label')}
          >
            {title}
          </span>
          <span
            id={facts ? `${id}-facts` : undefined}
            lang={own}
            className="min-h-lh truncate text-caption text-text-muted"
          >
            {facts}
          </span>
        </span>
      </button>
    </Tooltip>
  );
  if (!action) return card;
  return (
    <div className={cn('relative', widths[size])}>
      {card}
      {/* After the card, so that the card is what the list gives the focus to. */}
      <button
        type="button"
        onClick={action.onClick}
        aria-label={action.name}
        className="absolute inset-x-2 top-2 flex min-h-9 items-start rounded-full controller:min-h-12"
      >
        <span id={`${id}-badge`} lang={own} className="flex max-w-full">
          {mark}
        </span>
      </button>
    </div>
  );
}

export function PosterCardSkeleton({ size = 'default' }: { size?: keyof typeof widths }) {
  return (
    <div className={cn('flex flex-col gap-2', widths[size])}>
      <Skeleton className="aspect-2/3 w-full" />
      <Skeleton className="h-4 w-full" />
      <Skeleton className="h-3 w-1/2" />
    </div>
  );
}
