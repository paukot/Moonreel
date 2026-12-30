// SPDX-License-Identifier: GPL-3.0-or-later
import { use, useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { LibraryStatus } from '../api/bindings/LibraryStatus';
import type { PictureSource } from '../api/images';
import { LIST_STATUSES } from '../features/show/facts';
import { CARD } from './card';
import { CardPlace } from './cardRoom';
import { Facts } from './Facts';
import { Picture, type PictureWidth } from './Picture';
import { STATUS_ICONS } from './statusIcons';
import { Badge } from './ui/Badge';
import { cn } from './ui/cn';
import { ProgressBar } from './ui/ProgressBar';
import { Skeleton } from './ui/Skeleton';
import { Tooltip } from './ui/Tooltip';

/**
 * Room for two lines of title and one of facts, so that the cards of a grid are as tall. Facts
 * that do not fit in one line are not cut: the next one takes a line of its own.
 */
const WORDS =
  'flex w-full flex-col gap-1 px-1 pt-2 pb-1 min-h-[calc(2lh+--spacing(8))] controller:min-h-[calc(2lh+--spacing(9))]';
const titles = { default: 'text-label', large: 'text-body-lg' };
const widths = {
  default: 'w-37 xl:w-44 2xl:w-52 min-[2000px]:w-58 controller:w-46 controller:2xl:w-56',
  large: 'w-46 xl:w-52 2xl:w-60 min-[2000px]:w-66',
};
/** The same. A controller's cards need no other picture, except in a window too small for a sofa. */
const pictures: Record<keyof typeof widths, PictureWidth> = {
  default: { base: 37, xl: 44, '2xl': 52, wide: 58 },
  large: { base: 46, xl: 52, '2xl': 60, wide: 66 },
};

export interface PosterCardProps {
  /** The show's title: data, never translated. */
  title: string;
  /** The language of a title in another script than the page's. */
  lang?: string;
  /** The line below it: "Ep 7 in 2 days", or several facts, such as the format and the year. */
  facts?: string | readonly string[];
  image?: PictureSource;
  /** AniList's colour of the poster, behind it while it loads. */
  color?: string;
  size?: keyof typeof widths;
  /** AniList's score as it is written, such as "★ 8.1". Stands at the end of the facts. */
  score?: string;
  /** The list the show is on, as a mark in the corner of the poster. */
  status?: LibraryStatus | null;
  /** Its place in a list of the best. Only said: `RankCard` shows it. */
  rank?: number;
  /** How far the episode was watched, from 0 to 1. */
  progress?: number;
  badge?: {
    icon: ReactNode;
    label: string;
    tone?: 'default' | 'accent';
    /** Makes it a control of its own, beside the card. `name` says which show's it is. */
    action?: { name: string; onClick: () => void };
  };
  onClick?: () => void;
}

export function PosterCard({
  title,
  lang,
  facts: said,
  image,
  color,
  size = 'default',
  score,
  status,
  rank,
  progress,
  badge,
  onClick,
}: PosterCardProps) {
  const { t, i18n } = useTranslation(['a11y', 'common']);
  const id = useId();
  const place = use(CardPlace);
  // A row or a grid says how wide its cards are. Any other list leaves it to them.
  const width = place ? 'w-full' : widths[size];
  const facts = typeof said === 'string' ? [said] : (said ?? []);
  // The card is in the title's language; what the interface says on it is not.
  const own = lang && i18n.language;
  // Which address failed, so that a new one is tried again.
  const [failed, setFailed] = useState<string>();
  const shown = image?.src === failed ? undefined : image;
  const says = facts.length > 0 || score !== undefined;
  const described = [badge && `${id}-badge`, status && `${id}-status`, says && `${id}-facts`].filter(Boolean).join(' ');
  const listed = status && t(LIST_STATUSES[status]);
  const StatusIcon = status && STATUS_ICONS[status];

  const action = badge?.action;
  const mark = badge && (
    <Badge icon={badge.icon} tone={badge.tone}>
      {badge.label}
    </Badge>
  );
  const card = (
    <Tooltip label={listed ? `${title}\n${listed}` : title}>
      <button
        type="button"
        onClick={onClick}
        tabIndex={place?.tabIndex}
        aria-labelledby={rank === undefined ? `${id}-title` : `${id}-rank ${id}-title`}
        lang={lang}
        aria-describedby={described || undefined}
        className={cn(
          'group flex flex-col rounded-lg text-start text-text',
          'transition-[scale] duration-(--duration-base) ease-standard focus-visible:scale-(--focus-scale)',
          width,
        )}
      >
        {rank !== undefined && (
          <span id={`${id}-rank`} lang={own} hidden>
            {t('rank', { rank })}
          </span>
        )}
        <span
          className="relative block aspect-2/3 w-full overflow-hidden rounded-lg bg-surface-3"
          style={shown ? { backgroundColor: color } : undefined}
        >
          {shown ? (
            <Picture
              image={shown}
              width={place?.width ?? pictures[size]}
              alt={title}
              className="size-full"
              onFail={() => setFailed(shown.src)}
            />
          ) : (
            // The title again, where the art should be: the card's name already says it.
            <span aria-hidden="true" className="flex size-full items-center justify-center p-3">
              <span className="line-clamp-4 text-center text-label wrap-anywhere">{title}</span>
            </span>
          )}
          {((badge && !action) || StatusIcon) && (
            <span lang={own} className="absolute inset-x-2 top-2 flex items-start gap-1">
              {badge && !action && (
                <span id={`${id}-badge`} className="flex min-w-0">
                  {mark}
                </span>
              )}
              {StatusIcon && (
                <span className="ms-auto rounded-full bg-surface-4 p-1 text-text">
                  <StatusIcon className="size-4" />
                  <span id={`${id}-status`} className="sr-only">
                    {listed}
                  </span>
                </span>
              )}
            </span>
          )}
          {progress !== undefined && (
            <ProgressBar
              value={progress}
              label={t('watch_progress')}
              onPicture
              // Clear of the round corners, which would hide its ends.
              className="absolute inset-x-2 bottom-2 w-auto"
            />
          )}
        </span>
        <span className={cn(WORDS, titles[size])}>
          <span id={`${id}-title`} className="line-clamp-2 wrap-anywhere group-hover:underline">
            {title}
          </span>
          {says && (
            <span
              id={`${id}-facts`}
              lang={own}
              className="flex flex-wrap text-caption text-text-muted *:max-w-full *:truncate"
            >
              <Facts facts={facts} />
              {score !== undefined && ' '}
              {score !== undefined && <span className="ms-auto text-text-secondary">{score}</span>}
            </span>
          )}
        </span>
      </button>
    </Tooltip>
  );
  if (!action) return card;
  return (
    <div className={cn('relative', width)}>
      {card}
      {/* After the card, so that the card is what the list gives the focus to. */}
      <button
        type="button"
        onClick={action.onClick}
        tabIndex={place?.tabIndex}
        aria-label={action.name}
        className={cn(
          'absolute start-2 top-2 flex min-h-9 items-start rounded-full controller:min-h-12',
          // The mark of the list stands in the other corner.
          status ? 'end-10' : 'end-2',
        )}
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
    <div className={use(CardPlace) ? 'w-full' : widths[size]}>
      <Skeleton className="aspect-2/3 w-full rounded-lg" />
      <div className={cn(WORDS, titles[size])}>
        <Skeleton className="h-4 w-full" />
        <Skeleton className="h-3 w-1/2" />
      </div>
    </div>
  );
}

/**
 * Some of them, each where a card of the grid will stand (VirtualRows): with its gap, which does not
 * grow with the text.
 */
export function PosterGridSkeleton() {
  return (
    <div
      className="grid grid-cols-[repeat(auto-fill,--spacing(37))] justify-between min-[2000px]:grid-cols-[repeat(auto-fill,--spacing(58))] xl:grid-cols-[repeat(auto-fill,--spacing(44))] 2xl:grid-cols-[repeat(auto-fill,--spacing(52))] controller:grid-cols-[repeat(auto-fill,--spacing(46))] controller:2xl:grid-cols-[repeat(auto-fill,--spacing(56))]"
      style={{ gap: CARD.gap }}
    >
      {Array.from({ length: 12 }, (_, at) => (
        <PosterCardSkeleton key={at} />
      ))}
    </div>
  );
}
